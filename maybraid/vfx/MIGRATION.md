# VFX migration from main

Baseline: `main` at `c2aea377c` (the API before #1662).

## 1. Put placement on the entity

Before:

```rust
let dust = Dust::rolling_wave(&server, &mut meshes);
commands.spawn_scene(Effect {
    recipe: dust,
    spawn: VfxSpawn {
        transform: Transform::from_xyz(2.0, 0.0, 4.0),
        scale: 0.8,
        seed: Some(7),
        ..default()
    },
});
```

After (using `bevy::scene::prelude::bsn`):

```rust
let placement = Transform::from_xyz(2.0, 0.0, 4.0)
    .with_scale(Vec3::splat(0.8));
commands.spawn_scene(bsn! {
    ~{placement}
    @{Effect::new(Dust::rolling_wave())
        .with_spawn(VfxSpawn { seed: Some(7), ..default() })}
});
```

`VfxSpawn` keeps intensity, playback, tint, seed, and palette. Its `transform`,
`scale`, and scale-clamping APIs are removed, along with `ScaleBounds` and
`EffectDefinition::with_scale_bounds`. If both old placement scale and scalar scale
were set, multiply them into the entity's `Transform::scale`. Apply any desired
scale limits at your call site. `spawn_vfx` still returns a root entity; insert its
`Transform` to place it. Existing layer transforms remain relative to that root.

## 2. Author flipbooks by path; compose reusable layers

Replace `FlipbookPart::load(&server, path, mesh, duration)` with
`FlipbookPart::new(path)`, or use the shorter layer constructor below. Loading,
the shared proxy mesh, and manifest timing are supplied by the runtime.

```rust
use bevy::prelude::*;
use maybraid_vfx::{EffectLayer, EffectLayerGroup, EffectRecipe};

struct ImpactLayers;

impl ImpactLayers {
    fn layers(&self) -> EffectLayerGroup {
        EffectLayer::flipbook_path("vfx/dust/rolling_wave.flipbook.json")
            .with_name("ground dust")
            .into_group()
            .repeated(2)
            .staggered(0.15)
    }
}

#[derive(Component, Clone, EffectRecipe)]
#[effect(name = "impact", layers = Self::layers)]
struct Impact { size: f32 }

impl Impact {
    fn layers(&self) -> EffectLayerGroup {
        ImpactLayers.layers().scaled(self.size).delayed(0.05)
    }
}
```

The derive calls your layer function with `&self`; handwritten `EffectRecipe`
implementations still work. Arrays, vectors, and groups are accepted. Prefer layer
constructors; direct `EffectLayer` literals now also need `name`, `motion`, and `variation`
(default each to `None`). Combine
multiple groups with `EffectLayerGroup::from_groups`, or use
`EffectDefinition::from_groups` in a handwritten recipe.

`with_translation` / `with_rotation` preserve the other transform fields.
Layer `with_scale` multiplies its local axis scale without moving it. Group
`scaled` also scales offsets, travel, and variation extents; `rotated`, `translated`, and `delayed` compose
in call order. Effects built from these parts reuse the existing runtime and asset loading.

## 3. Describe composition and motion in Rust

Static inputs are mesh geometry, angular-view RGBA flipbooks, or genuine 3D
density frames. A volume manifest describes voxels and timing, not a whole effect.
Rust describes layer arrangement, repetition, delays, seeded variation, and motion.
The shared runtime executes those descriptions; recipes do not select a CPU/GPU
backend. See [execution and profiling](LAYER_MOTION.md#execution-and-profiling).

```rust
let body = EffectLayer::mesh(
    MeshPart::new("vfx/body.glb#Mesh0/Primitive0", 1.2)
        .with_surface(surface)
        .with_dissolve_curve(ScalarCurve::smooth(0.0, 1.0).during(0.6, 1.0)),
);
let layers = body.into_group()
    .repeated(8)
    .radial(0.15)
    .staggered(0.02)
    .varied(LayerVariation { scale: 0.1, delay: 0.01, ..default() })
    .with_motion(LayerMotion {
        displacement: Vec3::X * 0.7,
        travel: ScalarCurve::ease_out(0.0, 1.0),
        scale: ScalarCurve::smooth(0.1, 1.0).during(0.0, 0.3),
        ..default()
    });
```

Put that construction in a composition type's `layers` method. `repeated(n)`
copies the entire source group n times, capped at 256 layers; `radial` points
local +X outward. Travel follows authored rotation in parent-local length units,
independent of the mesh's geometry scale. Root placement applies once afterward.
Curves use the loaded part's actual normalized lifetime, including delayed starts.

`MeshPart::new` is a single mesh with a Rust-configured toon/dissolve surface.
Existing explosion-lobe constructors remain available. For old direct `MeshPart`
literals, convert `mesh: handle` to `mesh: handle.into()`; prefer constructors
rather than filling the additional appearance fields manually.

`ParticleBurst { count, speed, lifetime, ..default() }.layers()` describes runtime
particles without compiling Hanabi assets in the recipe. Existing `ParticlePart`
handles still work. Per-instance values are backed by shared immutable programs.

Use `VolumeFlipbookPart::new(path).with_tint(color).with_opacity(0.8)` for a baked
volume, optionally adding `with_opacity_curve(ScalarCurve::linear(1.0, 0.0))`.
Cards support the same opacity curve; neither can turn angular-view images into
spatial voxels. See [layer motion](LAYER_MOTION.md) for the exact curve/space rules.

## 4. Preview and iterate

In your playground app, register a factory once:

```rust
use vfx_playground::VfxPreviewAppExt;
app.register_vfx_preview("impact", || Impact { size: 0.8 });
```

Run `/show impact --seed 7`. The inspector shows zero-based layer indices,
pending/loading/playing/finished state, and flipbook frames. `/solo 1`, `/mute 0`,
`/unsolo`, and `/unmute` rebuild the selection with the same seed. `/pause` then
`/step 0.0666667` advances simulation by that many seconds; playback speed still
applies. `/reset` rebuilds from the factory. `/show` clears layer selections.

For asset edits, `/reload` requests manifest/image reloads; `/reset` after loading
recreates materials. Rust recipe edits require recompilation. Failures show the
recipe, layer, manifest path, and loader/dependency error, and stop automatic replay.
