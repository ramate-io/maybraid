# District walks on Apple M4 Pro

The [four-quarter benchmark](../README.md) ran on an M4 Pro with 16 GPU cores, 48 GB of memory, macOS 27.0.1, Metal 4 and AC power. The integration combines [the original districts](https://github.com/ramate-io/maybraid/commit/f313ed0fa74e9a72c2d9f8839cd91a3436ac94b1) with [Discovery](https://github.com/ramate-io/maybraid/commit/ed843d8e7a8e13b6dead2b33d6cfaac5ebcd3b76). Each walk used the same 1920×1080 fullscreen display, Native style, Low shadows, proxy canopy and sky phase 0.56. The physical viewport and foreground window were checked independently.

## Controller walks

Seed 73, one out-and-back per route per variant. After 240 settling frames the controller issues movement requests at a 3.6 m/s cap and steers toward the two endpoints. The fixed simulation step is 1/60 s. Frame times are measured separately with a wall clock.

| Route | Final distance | Final FPS | Final p95 | Worst frame before | Worst frame after |
|---|---:|---:|---:|---:|---:|
| Two Suns | 60.39 m | 60.00 | 17.65 ms | 110.10 ms | 21.91 ms |
| Iron Hall | 71.62 m | 60.00 | 17.57 ms | 58.86 ms | 24.40 ms |
| Saffron Exchange | 75.72 m | 59.99 | 17.58 ms | 100.71 ms | 21.48 ms |
| Palm Court | 63.58 m | 59.99 | 17.64 ms | 25.70 ms | 24.87 ms |
| Two Suns gate to Iron Hall | 65.64 m | 59.99 | 17.63 ms | 130.87 ms | 24.75 ms |

Four frames exceeded 33 ms before warmup changes and none did in the final 5,631 frames. In separate diagnostic runs the synchronous pipeline queue took 107 ms at the Two Suns turn and 115 ms near the crossing. Briefly including off-axis meshes during loading helped the turn. The crossing still encountered clothing materials that arrive later, so the example also prepares four rigid and skinned layouts with and without UVs for forward and shadow draws. Compilation still costs time during loading. The optimization is scoped to the macOS controller example.

The [walk CSV](controllers.csv) labels the original runs `walks`, the off-axis experiment `optimized`, and the combined change `final-walks`. Time columns use ms, distance uses metres and `grounded` is the fraction of samples with ground contact. `over16` uses the full 1000/60 ms budget.

## Reproduction

Run in the Nix shell from the repository root. Use one visible window at a time. The last route joins two surveyed pads at one height in a shared catalog.

```bash
set -e
cargo build --locked --profile perf -p maybraid-world-playground --example quarters
export MAYBRAID_FULLSCREEN=1 MAYBRAID_VSYNC=off MAYBRAID_VISUAL_STYLE=native
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_SKY_PHASE=0.56
export MAYBRAID_SUNS_FIRST=1
unset MAYBRAID_QUARTER_REFERENCE MAYBRAID_QUARTER_AUDIT MAYBRAID_ROUTE_STILLS
unset MAYBRAID_QUARTER_PIPELINES MAYBRAID_QUARTER_NO_PRIME MAYBRAID_QUARTER_ANNEX MAYBRAID_ROUTE_XZ
out=$(mktemp -d)
for view in sun-cross iron-nave lane palm-stop sun-gate; do
    if [ "$view" = sun-gate ]; then export MAYBRAID_QUARTER_ANNEX=1; fi
    MAYBRAID_QUARTER_ROUTE="$view" "${CARGO_TARGET_DIR:-target}/perf/examples/quarters" "$out/$view" 73 "$view"
done
echo "$out"
```

Set `MAYBRAID_QUARTER_NO_PRIME=1` for the control. For unscored runs use `MAYBRAID_QUARTER_PIPELINES=1` to time the queue or `MAYBRAID_ROUTE_STILLS=1` for screenshots. A separate negative check with `MAYBRAID_ROUTE_XZ=0,26.9,9,26.9` on `lane` contacts a vendor counter at 2.27 m and exits unsuccessfully as expected.

The example uses the real motor, street-level compound shapes attached to page owners and scripted input. It does not verify every interior, controller input binding, independent district streaming or the shipped game's loading flow.

## Stationary and GPU results

The [stationary CSV](stationary.csv) includes the original three-seed sweep (`pr`) and integration (`main`). Both passed the guide's 16-pose checks for each seed. The initial standalone run exceeded 60 FPS. Both binaries later paced near the display's 60 Hz despite requesting Immediate presentation. The back-to-back seed 73 comparison (`replay` and `matched`) averaged 60.00 and 60.01 FPS with p95 of 18.07 and 18.12 ms. Peak physical footprint rose from 2,309.5 to 2,493.8 MiB. The 60 Hz ceiling limits throughput comparisons.

The [Metal CSV](metal.csv) compares separate 5.5 s poses on the original and integrated builds. Frame groups exclude incomplete passes, the first 1.25 s, the final 0.20 s and capture boundaries. GPU busy is the union of per-frame app GPU intervals in ms. Other pass times can overlap. The integrated street views averaged 10.88–13.50 ms of GPU busy time. The Saffron lane was heaviest. Opaque fragments dominated, and the data did not warrant reducing district detail.
