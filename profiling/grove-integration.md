# Native grove integration benchmark

On **maybraid-gpu**, check out the integration PR and enter the Nix shell.
Keep the Mac on power, keep Maybraid frontmost, and fix display resolution,
render scale, quality, seed and saved-player state across runs. Close other
profilers and games first.

## Build and capture

```bash
cd /Users/l-monninger/dev/maybraid-gpu
nix develop
cargo build -p maybraid --bin maybraid --release --locked --features bevy/trace_tracy
profiling/grove-integration.sh --dry-run --repeats 3
profiling/grove-integration.sh --collector tracy --repeats 3 \
  --current "$PWD/target/release/maybraid" \
  --out "$PWD/profiling/captures/grove-integration-tracy"
```

Each repeat runs the standing `canopy-noon` view and the streaming
`biome-traverse` route. For each scenario the script runs legacy → current
GPU, then the reverse order. Both use the same executable. The
`MAYBRAID_EXPERIMENT_TREE_FIELD` settings are `legacy` and `gpu`. Native worlds
default to GPU ownership, so the legacy override matters. Check ownership,
capacity fallback, placement counts, collision behavior and screenshots in
each arm. VSync and diagnostic overrides are disabled.

## Compare with the previous canopy implementation

Add the optional third arm to separate prior GPU work from the integration.
Use the same release profile, toolchain and Tracy feature.

```bash
git worktree add --detach /tmp/maybraid-grove-ad49bf2 ad49bf2
(cd /tmp/maybraid-grove-ad49bf2 && nix develop --command \
  cargo build -p maybraid --bin maybraid --release --locked --features bevy/trace_tracy)
mkdir -p "$PWD/profiling/captures/saved-binaries"
cp /tmp/maybraid-grove-ad49bf2/target/release/maybraid \
  "$PWD/profiling/captures/saved-binaries/maybraid-ad49bf2"
git -C /tmp/maybraid-grove-ad49bf2 rev-parse HEAD > \
  "$PWD/profiling/captures/saved-binaries/maybraid-ad49bf2.commit"
```

If this machine overrides `CARGO_TARGET_DIR`, adjust the copy source.
Keep the saved binary and its commit together. The suite records executable
paths, SHA-256 hashes, checkout HEAD and dirty state in `benchmark-binaries.json`.
The flight metadata identifies the launching checkout.

```bash
profiling/grove-integration.sh --collector tracy --repeats 3 \
  --baseline "$PWD/profiling/captures/saved-binaries/maybraid-ad49bf2" \
  --out "$PWD/profiling/captures/grove-integration-tracy-baseline"
```

The order becomes legacy → previous GPU → current GPU and then its reverse.

## Silhouette and ground cover comparison

For the visual pass stacked on [#1715](https://github.com/ramate-io/maybraid/pull/1715),
use the same baseline procedure with `d937a6266` in place of `ad49bf2`.
Count sites, branch records, collision capsules and emitted instances by band.
Report habitat changes alongside timing differences since layer weights changed.
Pay particular attention to near-band overdraw in mixed Tall Grass and Monster
Grass, transitions through 54/72/90 m, and cold construction of a new grove.
The GPU path should upload one site per grass placement and leave legacy blade
runs and proxy kits unbuilt. Check that distant blades keep area when the card
template has just two endpoints. Use the [study shots](../maybraid/world/layers/vegetation/tree-field-playground/PILOT.md)
to compare silhouettes independently of the timed routes.

## Neighborhood populations

Use the same procedure with the [silhouette baseline](https://github.com/ramate-io/maybraid/pull/1717)
at `e802b55d8`. Separate admission from stationary and moving frames. Record
the population dispatches on new tile admission, the 4,420-byte input per tile,
the 180 KiB reserved descriptor range per tile and the resulting list sizes.
Check that crossing a boundary with both neighbors resident reuses both
populations. Camera motion should only refresh selection. Check card overdraw
at the 54/72/90 m transitions. The [ecology shots](../maybraid/world/layers/vegetation/tree-field-playground/README.md#grass-populations)
override distance bands for inspection and are unsuitable for timing.

## Metal and shadows

After Tracy, run Metal separately. Use the same `--baseline` if applicable.

```bash
profiling/grove-integration.sh --collector metal --repeats 3 --full-shadows \
  --current "$PWD/target/release/maybraid" \
  --out "$PWD/profiling/captures/grove-integration-metal"
```

Both collectors start with shadows off. `--full-shadows` adds a second matrix
with `MAYBRAID_SHADOWS=high` and `MAYBRAID_CANOPY_SHADOWS=full`. Compare each
lighting configuration separately. Trees cast and receive directional shadows.
Grass has no native shadow-map pass.

Metal requires Xcode, foregrounding permission and `tracy-capture` to drain
the Tracy-enabled binary. The wrapper requests 25 seconds for canopy and
400 seconds for traverse, with a 420-second timeout. Instruments attaches
after the start event. Check event coverage and compare matching route
sections. Record any collisions, timed-out `goto` commands or route differences.
Discard incomplete, occluded or throttled runs.

## Report

- Give repeat medians and paired deltas in milliseconds by scenario, lighting,
  order and arm. Include application-interval mean, p50, p95, p99 and counts
  above 16.67 ms and 33.3 ms for each measured window.
- Report Tracy admission, selection, upload and submission CPU zones. Use
  Instruments traces and per-pass CSV for actual GPU time, including compute,
  opaque and shadow passes. Record dispatch and indirect draw counts.
- Record resident sites, trees, branches, leaves and expanded blades. Separate
  upload bytes from allocated buffer capacity. Collect process footprint and
  GPU allocations separately if instrumented. This suite has no memory sampler.
- Preserve the binaries manifest, logs and paired captures. Follow the
  [Traces publishing guide](../CONTRIBUTING.md#release-identity).

The wrapper checks for other games and profilers before each flight and holds
`/tmp/maybraid-grove-integration.lock` for the suite. Check its PID before
clearing any stale lock. A one-repeat dry run prints eight flights, or 24 with
the baseline and full shadows, without launching a profiler.

## Residency and geometry retest

Use the saved [bd44a27cf4](https://github.com/ramate-io/maybraid/commit/bd44a27cf43e03cbafb12bdb53e9a1e49a5ecd38)
build as the GPU baseline, plus the candidate binary in legacy and GPU modes.
The existing wrapper calls every previous binary `baseline-ad49bf2-gpu`.
Record the actual executable hash and commit next to that label. Match the
original fullscreen 1080p, VSync off, shadows off runs. Keep the resolution,
quality, seed, clock, camera and route scripts fixed. Save the original traces.

### Check correctness first

Run the following with a graphics adapter. The pressure test reserves addresses
without uploading a large dummy buffer. It checks retention and recovery, grass
release, and retirement when either the root or its ancestor becomes disabled.

```bash
cargo test --locked -p chico tree_field::residency:: -- --include-ignored --nocapture --test-threads=1
cargo test --locked -p chico authored_palms_and_banyans -- --nocapture
```

For a separate untimed world run, use `MAYBRAID_TREE_DIAGNOSTICS=1` and include
`maybraid.grove_owner=info,maybraid.tree_field=info` in the logging filter.
Launch the saved route directly with a normal release binary. The timed
wrapper explicitly unsets diagnostics. Check the following on arrival, after
settling, on departure and on return.

- Match `grove present`, `grove catalogs` and `grove retire` by origin cell
  (X/Z tile plus Y layer) and generation (scene entity). Wood and grass can
  share an owner. Distinct active generations, a legacy owner with a field
  catalog or an active hidden catalog are errors. Capture the affected keys
  and events. These are main-world receipts. Confirm actual draws separately.
- Check for legacy admission messages, repeated coverage waits, missing
  InheritedVisibility and duplicate owners. Detail pressure should leave the
  compact tree visible. Exhausting even the compact budget can delay a new
  owner. Inspect the same viewpoints for holes and abrupt switches, including
  90/165/205/260 m and the 1 km boundary. Compare plant counts, silhouettes,
  collision capsules, player route and NPC counts. Grass must remain collider-free.
- Use a Metal frame capture to identify the `grove/wood`, `grove/foliage`
  and `grove/ground-cover` markers. Compare against `grove/kit-wood`,
  `grove/kit-leaf`, `grove/kit-frond` and `grove/terrain-proxy` pipeline labels.
  The last is an independent distant terrain representation. Its presence
  alone does not establish duplicate draws for one grove.

### Short first pass

Start with matched origin and jungle captures using the saved scripts from
the previous run. The stock wrapper only covers canopy-noon and biome-traverse.
For a custom saved script use the flight launchers with the same controls and
explicit binary, phase, and repeat. Use the original jungle pose and seed.
If coverage differs, report the workload difference before comparing cost.
Run both orders. Expand to the traversal and dense crossing once verified.

- Compare opaque vertex and fragment GPU time, selection and total busy
  time separately. At the origin the supplied baseline was 16.11 ms vertex,
  14.62 ms fragment, 0.36 ms tree selection and 32.38 ms busy. Stage intervals
  may overlap. Jungle had no equivalent Metal breakdown.
- Separate CPU work in generation, collider creation, catalog drain,
  selection, buffer packing and queue submission from waiting for a frame,
  drawable or GPU completion. Check for cold upload spikes and steady-state
  rebuilds. A long application interval alone cannot locate a CPU bottleneck.
- Keep the original [catalog comparison](https://github.com/ramate-io/maybraid/pull/1652)
  in view. Check one shared compute submission per kind and view, unchanged
  frames reusing selection, and queue submissions within three of legacy.
  Report p50/p95/p99, missed frames, resident bytes, actual workload and
  paired deltas for all four routes. Retain traces and screenshots.
