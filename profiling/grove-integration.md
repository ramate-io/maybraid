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
