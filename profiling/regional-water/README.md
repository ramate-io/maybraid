# Regional geography and water review

Implementation for [#1690](https://github.com/ramate-io/maybraid/issues/1690), [#1691](https://github.com/ramate-io/maybraid/issues/1691), [#1692](https://github.com/ramate-io/maybraid/issues/1692), [#1693](https://github.com/ramate-io/maybraid/issues/1693), [#1694](https://github.com/ramate-io/maybraid/issues/1694), [#1695](https://github.com/ramate-io/maybraid/issues/1695), and [#1696](https://github.com/ramate-io/maybraid/issues/1696).

The implementation is reviewable in two dependent stages: shared terrain-character and hydrology primitives, followed by Durham generation, world integration, water presentation and capture tooling. The base is `c2aea377cebc0963fa0a185f15dd2da558a93160`. Neither stage changes buoyancy forces or moves the gameplay water surface with visual waves.

## Review status

This is a draft implementation with real software-rendered evidence and deterministic diagnostics. It does **not** claim all seven issues meet visual/performance acceptance. In particular, full Discovery traversal, hardware GPU timings, 8 GB unified-memory behavior, and the complete interaction/LOD camera matrix remain unverified. Regional layouts currently repeat a seeded spatial template, crests end within their regional allocation, and the lake's authored lobes and coarse cliffs remain visually apparent.

## Architecture and issue assessments

| Scope | Implementation and evidence |
| --- | --- |
| Regional terrain / #1690 | [Regional report](regional.md): independent terrain character, bounded mountain/plain/plateau transforms, Jersey conditioning, boundary/rebuild tests and sampled costs. |
| Drainage and large lakes / #1691, #1693 | [Drainage report](drainage.md): immutable bounded basin proposals, owner-resolved DAG, stable features, conservative bounds, grade realization, connected lake necks and regional maps. |
| Rim and backfill / #1692 | [Blending report](blending.md): hydraulic identity, exposed union shore, residual terrain, protected channels and actual-field diagnostic. |
| Waves and flow / #1694, #1695 | [Water report](water.md): cached surface channels, bounded geometric waves, depth/reflection/foam shader, coherent reach current and rest-edge LOD envelope. |
| Contacts / #1696 | [Interaction report](interactions.md): bounded transient history, swept hull contacts, visibility masks, impact/ripple/wake shader and player stance integration. |

Neighborhood collection stays in HCSG owners. Coarse regional and drainage plans never generate fine terrain; transient contact history stays outside procedural generation. Geneva names connected geographical bodies from stable authored keys. The new water mesh recipe is cached, with no per-frame mesh rebuilding.

## Validation

The final integrated command below passed **257 tests**, with no failures (90 Durham, 6 playground, 13 render-item, 14 shaders, 44 stamps, 74 watershed unit tests, 14 joined-hydrology integration tests, 2 shoreline regression tests). Manual diagnostics were run separately. Coverage includes shader-helper registration, independently rebuilt cache identities, playground surface-resource availability, and custom-attribute disk-cache round trips with malformed-entry rejection. `cargo check --locked -p maybraid-world` passed, covering player, Geneva and downstream world consumers. The shader was separately resolved against actual Bevy WESL modules and Naga-validated with fog and MSAA both on/off. Actual Vulkan software rendering subsequently caught helper-loading, standalone resource-integration and warm-cache attribute-restoration issues, all fixed with regressions.

```sh
cargo test --locked --no-fail-fast -p render-item -p terrain-stamps -p terrain-watersheds -p terrain-shaders -p durham -p durham-playground
cargo check --locked -p maybraid-world
```

Changed Rust files are formatted with the repository configuration; the full repository formatter reports unrelated pre-existing differences outside this change. `git diff --check` passes. Compiler warnings in existing dependencies remain.

## Measurement conditions and limits

Measurements use an unoptimized development build, Linux x86-64 on a virtualized AMD EPYC 9V74 with five visible CPUs and about 17 GB RAM. Rendering uses Mesa 25.0.7 llvmpipe/LLVM 19 through Vulkan and Xvfb. This establishes that real Bevy pipelines execute, but software-renderer wall times cannot predict a hardware GPU or a machine with 8 GB unified memory.

Raw regional and basin numbers are in [regional-perf.txt](regional-perf.txt) and [basin-perf.txt](basin-perf.txt). Basin planning took 8.4–9.4 ms cold and 1.1–1.7 µs for warm lookup; realization took 1.7–3.2 ms, with 394–405 hydraulic nodes. Coarse planning retained no fine terrain values. Interaction bookkeeping measured 77.04 µs per synthetic wet mask and 8.57 µs per saturated upload selection, excluding actual terrain query/GPU costs. Per-vertex visual channels add 36 bytes; the contact uniform is 1,552 bytes and history payload is bounded to 6,144 bytes.

The seed-42 full-lake capture settled after 108.74 seconds, displaying 228 meshes and 415,462 vertices; process peak RSS was 917,412 KiB. Settling includes generation, software rendering and 60 mesh-stable frames, so it is neither a mesh-build timing nor a steady-state frame-time measurement. Capture readiness is a heuristic and not proof that all streaming cells have arrived.

See the [capture review](visual-review.md) for exact seeds, camera positions/quaternions, quality settings, artifacts and inspection findings. Reproduction commands are also documented in [the playground README](../../maybraid/world/layers/terrain/durham-playground/README.md).

## Baseline reproduction

The before build uses untouched terrain and water from `c2aea377cebc0963fa0a185f15dd2da558a93160`, with only [this capture harness patch](baseline-capture-harness.patch). Apply it with `git apply --unidiff-zero baseline-capture-harness.patch` in a detached worktree at that commit, build `durham-playground`, then use the exact before settings in the capture review. The harness registers the standalone playground HCSG session roots (which were missing at baseline), adds deterministic camera/readback control and records settings; it does not change terrain algorithms or materials.

## Generated mesh costs

[Actual generated-lake diagnostic](mesh-perf.txt), seed 42, center XZ `(14743,25824)`, cold HCSG per band, two alternating geometry-only/visual-water trials. These are development-build CPU timings with the software renderer stopped; two samples are diagnostic, not statistical benchmarking.

| Cell / resolution | Terrain mesh | Water geometry alone | Water with visual attributes | Water vertices / distinct XZ queries | Water vertex buffer |
| --- | ---: | ---: | ---: | ---: | ---: |
| 160 m / res2=5 | 203 ms | 246–250 ms | 427–432 ms | 4096 / 1089 | 278,528 B |
| 320 m / res2=4 | 65 ms | 71–84 ms | 117–144 ms | 1024 / 289 | 69,632 B |
| 640 m / res2=3 | 14 ms | 16.6–16.8 ms | 25.0 ms | 256 / 81 | 17,408 B |

Geometry-only uses the same newly generated water and mesher without the visual attributes; it is not the old world-generation baseline. Visual water has 68 B per vertex versus 32 B, with unchanged index buffers. An initial diagnostic exposed repeated expensive queries for duplicated CpuShot vertices. Exact-XZ memoization local to each mesh build removed those repeats without quantization or global state. Compared with [the initial diagnostic](mesh-perf-before-memo.txt), final visual mesh times roughly halved (initial 966–1004 ms, 232–258 ms, 47–48 ms). Cross-run timing noise remains; the direct structural reduction is 4096→1089, 1024→289 and 256→81 surface samples. The lookup table is temporary and bounded by the current mesh's distinct XZ positions.

Production release-build cost, sustained streaming retention and CPU/GPU frame-time distributions remain unmeasured. These debug times are too high to infer that a modest device meets a frame budget.
