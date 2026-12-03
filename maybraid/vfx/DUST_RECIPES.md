# Dust recipes: Rust composition, minimal baked assets

This stack builds on [#1662](https://github.com/ramate-io/maybraid/pull/1662)
and separates the work in [#1663](https://github.com/ramate-io/maybraid/pull/1663)
and [#1664](https://github.com/ramate-io/maybraid/pull/1664). The original commits
remain on `archive/vfx-cartoon-original-1663` and
`archive/vfx-surrealist-original-1664`; extracted/adapted commits credit mosb2bls.

## Copyable migration note

Recipes now describe mesh references and particle parameters without loading
assets or calling `compile(&mut World)`. Composition helpers are methods on
composition types: `LandingLobes::layers()`, `DustGrains::layers()`, and
`ParticleBurst::layers()`. They lower into the existing effect/layer/part runtime.

For cartoon dust, replace a baked `mesh_clip_path(...)` with `CartoonDust` and its
`LandingLobes` composition. The three existing GLB meshes are the static assets;
seeded placement, expansion, curl, rotation, and dissolve are evaluated in Rust.
No mesh animation export is needed. The default motion retains the reference
formulas; changing parameters intentionally changes the performance.

```rust
use bevy::prelude::*;
use maybraid_vfx::{CartoonDust, LandingLobes, LandingMotion};

let cartoon = CartoonDust {
    landing: LandingLobes {
        motion: LandingMotion {
            count: 20,
            radius: 1.3,
            strength: 1.4,
            direction: Vec3::Z * 0.3,
            duration: 1.2,
            ..default()
        },
        ..default()
    },
};
```

For surrealist dust, replace precompiled per-grain Hanabi assets and generated
grain tables with a `DustGrains` composition. Only the expensive density animation
is baked. Grain counts, burst timing, initial distributions, and launch strength
are Rust parameters; the shared particle runtime uses immutable programs with
independent instance properties.

```rust
use bevy::prelude::*;
use maybraid_vfx::{DustGrains, SurrealistDust};

let surrealist = SurrealistDust {
    radius: 1.2,
    grains: DustGrains {
        count: 40,
        bursts: 5,
        direction: Vec3::X,
        strength: 1.5,
        delay: 0.15,
        interval: 0.2,
        ..default()
    },
    shading: 0.0, // Disable the optional artistic density shading.
    ..default()
};
```

Spawn either through `Effect::new(recipe).with_spawn(VfxSpawn { seed: Some(13),
playback: 0.8, ..default() })`. Root placement remains an ECS `Transform`. Use the
same instance seed to reproduce procedural variation. Recipes are sampled when
spawning: editing the recipe component does not reconfigure a running instance.

Existing handle-based `ParticlePart` remains supported. `MeshPart` constructors
accept handles through `Into<MeshRef>`; direct struct literals need
`mesh: existing_handle.into()` and the new motion/surface fields (prefer the
constructors). Existing flipbook paths and volume manifests continue to work.

## Static assets and dynamic controls

| Component | Static input | Rust controls |
| --- | --- | --- |
| Cartoon lobes | Shoulder, Column, Swept GLBs | Count, seed, radius, strength, direction, duration, dissolve offset, toon palette/light bands |
| Surrealist density | Animated 3D density KTX frames and manifest | Placement/scale, instance playback, per-part tint, optional shading |
| Grains | No new baked asset | Count, timing, spawn radius, direction/spread, speed, size, lifetime, gravity, color, seed |

`DustGrains` supplies reasonable grain defaults using `ParticleBurst`; use that
lower-level composition directly when the recipe needs different size/lifetime/
gravity distributions. Grain gravity is world-space. Group/root scale affects
particle size and acceleration once; initial positions and velocities follow
Hanabi's existing global-space transform handling.

The baked volume cannot change its internal flow, react to a collision, or
deform around an obstacle. Scene depth clips the rendered volume; it does not
simulate interaction. Grain direction and strength do not alter baked flow.

## Export and review boundaries

The source-specific density capture tools exist to reproduce the original
volume. Packaging emits only density textures, manifest, and provenance; it
does not assemble the effect or generate Rust grain tables. The ordinary build
loads committed assets and never builds the historical source checkout.

The retained reference volume is 48 × 128 × 64 × 128 R16Float frames: **96 MiB
decoded**. Review resolution/frame-rate tradeoffs separately from renderer or
recipe design. Compression affects storage/transfer, not this decoded footprint.
See the [density export guide](../../bin/vfx/SURREALIST_VOLUME.md) and
[volume appearance guide](VOLUME_FLIPBOOK.md) for validation and software
rendering measurements; these are not hardware performance guarantees.

The original mesh-clip implementation remains available on its preserved branch
for future authored animation use. It is not a dependency of these recipes.

## Playground

```text
cargo run -p vfx-playground -- show cartoon-dust --seed 13
cargo run -p vfx-playground -- show surrealist-dust --seed 13
```

Both use the existing pause/play, step, reset, reload, solo/mute, and cancellation
workflow. `dust_instances` is the native transformed-instance/cleanup probe;
`toon_surface` and `volume_appearance_probe` isolate the rendering decisions.

## Validation of this stack

The final integrated run passed 94 library tests, two integration tests, and ten
playground tests. Coverage includes actual Hanabi shader-source generation,
seed reset at emission after readiness waits, mixed valid/failed sibling
cancellation, reference motion samples, mesh-set readiness, placement, and
volume interpolation.

Native Vulkan llvmpipe probes exercised transformed concurrent instances,
independent clocks, cancellation and natural completion. The cartoon probe
released all 32 per-instance materials; the surrealist probe released both
volume materials and its instance members. Captures were inspected, including
the volume intersecting opaque scene geometry. These are software rendering
and lifecycle checks; production hardware performance remains unmeasured.
