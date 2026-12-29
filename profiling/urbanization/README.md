# Richmond studies

## Which detail should move first?

[Issue #1659](https://github.com/ramate-io/maybraid/issues/1659) compares new
lane detail with repeated facade pieces. Richmond already instances shared GLBs
through SceneRef, and an Old City Market lane on `17b4f85dc` has graded terrain
but **zero** decorative paving. Enabling paving adds work to that world.

The first experiment isolates the cost of repeated transforms. Two controlled
40 × 7 m recipes use shared cuboids and the urban stone shader. A modular
[facade](parity/facade-parity.png) has 40 × 7 blocks. The
[lane](parity/lane-parity.png) has 80 × 10 smaller blocks on a 0.05 radian
slope. These are proxies for kit repetition. The facade is neither a GLB
loading benchmark nor a timing control for the lane. Choose the lane for its
higher instance count and regular spacing. It also has no moving parts or
portals to migrate.

### Equal-content comparison

The [patch](parity/patch-parity.png) and [reference](parity/lane-parity.png)
share placements, bevel-free shape, lighting, camera, material, shadow setting
and 9,600 stone triangles. They differ in 153 of 360,000 pixels (ImageMagick
AE, normalized RMSE 0.0000844). Both are visual-only. The test deliberately
excludes terrain physics and gameplay. Each frame also has a common ground
plane.

| Representation | Added mesh entities | Raw mesh input bytes | Shared CPU mesh payload |
|---|---:|---:|---:|
| Facade | 280 | 31,360 | 912 B |
| Lane | 800 | 89,600 | 912 B |
| Lane patches | 8 | 896 | 91,200 B |

Input bytes are the count times this build's 112-byte MeshInputUniform.
Geometry is 24 vertices × 32 bytes plus 36 u32 indices per box before
packing. The patch template repeats the source box 100 times once, with
lattice addresses in UV0. One lane alone barely amortizes that cost. These
are payload calculations, **not measured bus traffic**.

One normal Bevy mesh entity per patch gives a generational handle, conservative
bounds, standard binning, visibility, dirty input updates and indirect drawing
on supported backends. A local row and column resolve to a CPU pose or a WESL
vertex displacement. The shader uses the same expansion for depth and shadows.
No independent GPU allocator, per-stone ECS entity or camera-driven regeneration
is needed. A 5 m patch can submit stones outside the view when only its corner
is visible. Measure fragment and shadow costs before expanding this approach.

### Local smoke measurements

One unoptimized Linux run per arm, software Vulkan, 800 × 450, MSAA off,
synchronous pipelines, six warmup frames, 100 measured updates, explicit
device wait, screenshot outside the window. Compilation and other captures
shared the four CPU cores. These numbers check the harness and do not
establish native performance. Wall times include scheduling and software
rasterization. RSS includes the driver and engine.

| Arm | Initial spawn ms | p50 / p95 / p99 ms including wait | Peak RSS KiB |
|---|---:|---:|---:|
| Facade | 30.50 | 358.7 / 742.0 / 942.5 | 539,076 |
| Lane | 13.91 | 336.7 / 799.3 / 971.9 | 534,020 |
| Patch | 0.89 | 499.3 / 875.8 / 1184.3 | 541,952 |

The patch run was slower in this environment. Leave Discovery paving disabled
by default. Set `MAYBRAID_URBAN_PAVING=1` before launch to inspect the
prototype on real market corridors. This comparison against bare pads is an
artistic expansion only. The existing grade and support remain authoritative.
Inspect turns for overlapping rows and check the small top offset against
composed terrain at junctions.

## Native handoff for maybraid-gpu

Run on power with fixed quality, no concurrent workloads and the same toolchain.
From the repository root inside the Nix shell, record the commit and adapter.
Use a fresh output directory for each run.

```sh
cargo build --release --locked -p urbanization-developments --example urban_study
out=profiling/captures/urban-$(git rev-parse --short HEAD)
mkdir -p "$out"
i=0
for arm in facade lane patch patch lane lane patch patch lane; do
    i=$((i+1))
    /usr/bin/time -l "target/release/examples/urban_study" "$arm" "$out/$i" 600 \
        2>"$out/$i-$arm.log"
done
target/release/examples/urban_study market "$out/market" 120
```

1. Compare lane and patch pixels first. Report each arm's load and steady
   distributions separately. The update clock includes render work. Use
   Tracy for attribution and Metal for GPU pass times.
2. In Discovery use the same seed, saved position, sun and recorded movement.
   Alternate the baseline and art revisions with the same paving setting.
   Record the overlook, lane, shop threshold, landing and return after
   streaming out. Verify walk compounds, doors, stair routes and interaction
   state at each transition. Check another seed before drawing conclusions.
3. Follow the [Tracy workflow](../grove-integration.md) with that urban route
   and the [Metal capture guide](../gpu-frame-capture.md). Separate main
   generation, extraction, preparation, transform updates, live and retired
   entities, colliders, streaming stalls, resident bytes and dirty uploads.
   Check unchanged neighbors during a turn and after one patch retires.
   Count submits and vertex, fragment, depth and shadow costs. Preserve both
   captures and the exact script. No native counters were collected here.

## Frozen artistic baseline

The pre-expansion, high-detail, flat-ground seed 73 study of main
(`17b4f85dc`, 300 m square) has 41 stalls on five sites.
[Overlook](before/market-overlook.png) · [Roofs](before/market-roofs.png) ·
[Lane](before/market-lane.png). The lane camera is obstructed by an old stall.
Keep that pose to test whether the new layout opens the sightline.
