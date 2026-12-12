# Maybraid VFX

Real-time VFX: GPU particles, flipbooks, mesh lobes, and short-lived composite hosts.

Shaders and [`MaterialRef`](../../material-ref) recipes stay in their domain crates. This crate is the effect graph. First delivery is the fiery explosion from [#945](https://github.com/ramate-io/maybraid/issues/945): reusable `flash`, `fireball`, `smoke`, and `sparks` layers, composed as `fiery_explosion`. Module layout and the authored-asset / runtime split are in [CONTRIBUTING.md](../CONTRIBUTING.md).

Near fire and smoke use overlapping mesh lobes with a crate-owned stylized material. Flipbook cards remain the distant / wisp layer. Spawn typed recipes with `Effect::new(recipe)`, or use the flattened `Vfx` / `spawn_vfx` path. Root placement is ordinary scene composition; layer-local transforms and scales remain relative. Intensity scales particle count and emission. Playback speeds the authored layer envelope without changing those ratios. `ExplosionPalette` recolors mesh, particles, and light; `tint` multiplies that palette. Flipbooks store heat and shape, not baked orange. An omitted seed is generated; an explicit seed reproduces sampled lobe variation. Shared Hanabi assets are never mutated per instance.

```text
cargo test -p maybraid-vfx
cargo run -p vfx-playground
```

## Authoring and placement

Recipes do not load flipbook assets or allocate proxy meshes:

```rust
use bevy::prelude::*;
use bevy::scene::prelude::bsn;
use maybraid_vfx::{Dust, Effect, EffectDefinition, EffectLayer, EffectRecipe, FlipbookPart, FlipbookRef, VfxSpawn};

#[derive(Component, Clone)]
struct RollingDust;

impl EffectRecipe for RollingDust {
    fn effect_definition(&self) -> EffectDefinition {
        EffectDefinition::new("rolling-dust", [
            EffectLayer::flipbook(FlipbookPart::new(
                FlipbookRef::path(Dust::ROLLING_WAVE),
            ))
            .with_delay(0.15)
            .with_transform(Transform::from_xyz(0.0, 0.1, 0.0))
            .with_scale(0.8),
        ])
    }
}

fn spawn(mut commands: Commands) {
    commands.spawn_scene(bsn! {
        Transform::from_xyz(2.0, 0.0, 4.0).with_scale(Vec3::splat(1.5))
        @{Effect::new(RollingDust).with_spawn(VfxSpawn {
            playback: 0.5,
            seed: Some(7),
            ..default()
        })}
    });
    // Existing baked recipe, at identity by default:
    commands.spawn_scene(Effect::new(Dust::rolling_wave()));
}
```

Any direct `.flipbook.json` path works without a central registry entry.
`FlipbookRef` follows `SceneRef`'s path identity convention: Bevy's `AssetServer`
deduplicates the typed asset and owns dependency loading. The shared runtime
resolves a reference when its layer is realized, supplies one standard rectangle
proxy mesh per world, and stores the handle separately on the runtime child.
Recipes and pending layers contain no resolved flipbook handles.

`VfxSpawn` contains playback, seed, tint, intensity, and palette only. The effect
requires an identity `Transform` if absent; it never inserts a competing placement
or clamps the caller's scale. For the flattened helper, insert a `Transform` on
the entity returned by `spawn_vfx`. Layer `transform.scale` and `layer.scale`
multiply within the root hierarchy.

Global-space Hanabi already transforms initial positions and velocities, so these
are not scaled again in instance properties. Billboard sizes, update acceleration,
and point-light range use the propagated world scale once. Their scalar scale uses
the largest absolute axis for nonuniform placement; geometry retains the full
transform. Soundwave world-space uniforms also follow the propagated layer pose.

## Packaged dust

`VfxLibrary::dust` is the shared eight-view baked dust recipe. It lowers through
the same layer composition, spatial scale, playback controls, instance ownership,
and cancellation/cleanup as other effects. `commands.spawn_scene(Effect::new(recipe))`
retains `Dust` on the root for typed queries. Each instance owns its material
clock; all instances share the KTX2 texture and standard proxy mesh. `intensity` adjusts this baked
layer's brightness rather than spawning extra particles.

`PackagedVfxPlugin` registers typed `PackagedFlipbook` and `StaticVolume` loaders
for `.flipbook.json` and `.volume.json`. `VfxPlugin` includes it automatically.
Images load through Bevy's standard KTX2 decoder with linear clamp sampling;
their manifest-relative paths and handles remain normal AssetServer
dependencies. Configure the application's asset root to `maybraid/assets`, as
the game and playground already do. Await recursive dependency loading before
using a manifest's image. The runtime waits for the manifest and all image dependencies before starting at
frame zero, and derives duration from manifest timestamps. `EffectDefinition::duration()`
is only a planned lower bound for unresolved flipbooks; completion uses actual
layer clocks. The playground repeats after the previous instance finishes.
A manifest or dependency failure cancels the entire owning instance. Despawning
the root cancels loading/playback children and pending layers together; runtime
handles and per-layer materials are released through Bevy's normal asset lifecycle.

Use a camera with Bevy's `DepthPrepass` for independent scene-depth rejection
and soft contact fading of each captured plane; the playground enables it.
Without that prepass, the material uses an approximate blended depth. The bake
was authored at 20° elevation and supplies no scene lighting response or
volumetric simulation. Cold GPU pipeline compilation may skip opening frames;
warm the effect before comparing a precise authored timestamp.

See [asset metadata and provenance](../../assets/vfx/dust/README.md),
[offline export tools](../../../bin/vfx/README.md), and
[playground controls](../playground/README.md).

## Authoring conveniences

The [migration guide](../MIGRATION.md) has before/after examples from `main`.
Use `EffectLayer::flipbook_path(path)` for a resource-free flipbook layer, optionally
labelled with `with_name`. `with_translation` and `with_rotation` preserve other
local transform fields. `EffectLayerGroup` collects reusable layers and applies
relative delay, translation, rotation, and uniform scale in call order, then flattens
into the existing runtime. Group scaling moves offsets as well as resizing parts;
layer `with_scale` only resizes the part.

The re-exported `EffectRecipe` derive accepts
`#[effect(name = "impact", layers = Self::layers)]`. The layer function receives
`&self` and returns an iterator of `EffectLayer` (including a group). Generic recipe
parameters and handwritten trait implementations remain supported. The derive adds
no systems or registration requirements. See the playground's `VfxPreviewAppExt`
for optional custom `/show` factories and layer inspection.

## Animated 3D density

`EffectLayer::volume_flipbook_path(path)` composes a true 3D animated density part.
The existing capture-plane `FlipbookPart` remains available. See the
[volume authoring/export guide](../VOLUME_FLIPBOOK.md) for the asset contract,
rendering limits, lifecycle, and the isolated `volume-demo` preview.

### Deferred meshes and configurable particle bursts

`MeshPart::path` and `ParticleBurst` can be composed without an asset server,
`World`, or precompiled handles. Existing `ParticlePart` handles remain supported;
`MeshPart::duration_from_lobes` accepts either a handle or a `MeshRef`.

```rust,ignore
let body = EffectLayer::mesh(MeshPart::path(
    "vfx/body.glb#Mesh0/Primitive0",
    LobeKind::Smoke,
    vec![LobeSpec::new(Vec3::ZERO, Vec3::ONE).with_duration(0.8)],
));
let grains = ParticleBurst {
    count: 28,
    speed: Vec2::new(0.5, 1.4),
    gravity: Vec3::NEG_Y * 9.81,
    ..default()
}.layers().delayed(0.1);
let layers = EffectLayerGroup::from_groups([body.into_group(), grains]);
```

Mesh paths resolve when their layer is realized, including delayed layers.
Immediate geometry participates in the common readiness gate. Load failures
report effect, layer, and asset identity before cancellation. Cancelling a waiting
instance removes the pending work with its children.

`ParticleBurst` describes local sphere emission, radial/directional velocity,
upward velocity, lifetime and size ranges, gravity, and color. The runtime shares
immutable Hanabi programs by capacity bucket; all recipe values are instance
properties. The cache has at most thirteen buckets (1–4096 particles), so changing
colors or motion cannot grow it indefinitely. Intensity scales count up to 4096.
Zero count is supported, and `layers()` returns an empty group for zero count.
Invalid finite/range/count inputs report a contextual failure and cancel the effect.
The instance seed and flattened layer index determine the Hanabi PRNG seed.
Properties are sampled at spawn; editing a recipe does not reconfigure a running
emitter. This primitive is ballistic playback, without collisions or flow sampling.

For existing direct `MeshPart` struct literals, wrap a mesh handle with `.into()`
when assigning `mesh`. The existing constructor accepts handles unchanged.

## Dust effects

This integration adds ten runtime dust effects and two baked smoke explosion
recipes. Runtime effects offer motion presets A, B, and C in both styles.
A is the default. [Run the Playground previews](../playground/README.md#dust-previews).

### Framework changes

| Component or API | Where it lives | What it does |
| --- | --- | --- |
| [`LiveDensityPart`](src/parts/live_density.rs) | Shared VFX part | Composes moving static density shapes into a single volume per effect. Combined recipes provide motion and emission data. The part handles loading, rendering, and cleanup. |
| [`HerdDust` and `HerdDustPlugin`](src/effects/herd_dust.rs) | Opt-in controller under `effects/` | Reads actor and terrain snapshots and decides when and where to release dust. It uses shared mesh parts for Cartoon and `LiveDensityPart` for Combined. |
| [`PoseCurve`](src/motion.rs) | Shared layer motion | Samples local pose and optional deformation on the layer clock. Runtime Cartoon one-shots use it for procedural motion, and the baked Cartoon explosion uses it to sample its track. |
| [`MotionPreset`](src/effects/runtime_dust/preset.rs) | Dust recipe configuration | Selects A, B, or C independently of style. Typed one-shots keep their original recipe component on the root, so queries such as `With<CartoonLanding>` work with any preset. |

### Effects and preview names

| Effect | Cartoon | Combined | What it does |
| --- | --- | --- | --- |
| Landing | `cartoon-landing` | `combined-landing` | Kicks up dust at an impact point and spreads it along the ground. |
| Rolling Wave | `cartoon-wave` | `combined-wave` | Sends a rolling dust wave in the direction set by the scene transform. |
| Smoke Explosion | `cartoon-explosion` | `combined-explosion` | Plays a runtime smoke burst that rises, breaks up, and dissipates. |
| Herd Trail | `cartoon-herd-trail` | `combined-herd-trail` | Releases dust along individual actors' routes. |
| Herd Cloud | `cartoon-herd-cloud` | `combined-herd-cloud` | Forms a wider wake behind the moving herd using its measured formation. |
| Baked Smoke Explosion | `cartoon-explosion-baked` | `combined-explosion-baked` | Plays a 14-second Houdini take. Cartoon samples a mesh track, and Combined plays a 3D density sequence. |

Cartoon uses opaque toon-shaded meshes. Combined uses volumetric density and
requires camera `DepthPrepass` for opaque-object occlusion. Smoke Explosion
demonstrates both baked paths because its fixed choreography suits one-shot
playback. The other dust effects use runtime motion.

### Spawn a runtime one-shot

Use the same typed scene call for Landing, Wave, and Explosion. Set position
and heading on the root transform.

```rust,ignore
use bevy::{prelude::*, scene::prelude::bsn};
use maybraid_vfx::{
    effects::runtime_dust::{CartoonLanding, DustRecipe, MotionPreset},
    Effect,
};

let recipe = CartoonLanding::default().with_preset(MotionPreset::C);
let placement = Transform::from_translation(impact_point);
commands.spawn_scene(bsn! {
    ~{placement}
    @{Effect::new(recipe)}
});
```

### Drive Herd dust

Register `HerdDustPlugin` alongside `VfxPlugin`, then spawn one controller per
herd. Set `Mode::Trail` or `Mode::Cloud` and choose either style. Use
`HerdSettings::with_preset` to select B or C. Passing `HerdSettings` directly
selects A.

```rust,ignore
use maybraid_vfx::{
    effects::{
        herd_dust::{HerdDust, HerdDustPlugin, HerdSettings, Mode, Style},
        runtime_dust::MotionPreset,
    },
    VfxPlugin, VfxSpawn,
};

app.add_plugins((VfxPlugin, HerdDustPlugin));

let settings = HerdSettings {
    mode: Mode::Cloud,
    style: Style::Combined,
    spacing: 0.58,
    coverage: 1.0,
};
let preset = MotionPreset::B; // Use MotionPreset::C for preset C.
let herd = HerdDust::spawn(&mut commands, settings.with_preset(preset), VfxSpawn::default());
```

Update `HerdInput` on the returned entity before `lifecycle::tick_vfx_instances`.
Supply stable actor IDs, world-space ground contact positions and velocities,
ground normals and contact state, measured heights and footprints, and a terrain
snapshot that covers the released dust. Flag teleports on the relevant actors.
Set `emitting` to `false` to pause births and `true` to resume them. Set
`finished` to `true` to let the dust drain before the controller retires.
Released puffs drift and settle in world space. Each controller supports up
to 20 actors and 32 live puffs.

### Spawn a baked explosion

| Style | Typed recipe under `maybraid_vfx::effects` | Runtime package |
| --- | --- | --- |
| Cartoon | `cartoon_explosion_baked::CartoonExplosionBaked` | [Mesh track and provenance](../../assets/vfx/dust/cartoon_explosion_baked/provenance.json) |
| Combined | `combined_explosion_baked::CombinedExplosionBaked` | [Density sequence and provenance](../../assets/vfx/dust/combined_explosion_baked/provenance.json) |

```rust,ignore
use bevy::{prelude::*, scene::prelude::bsn};
use maybraid_vfx::{effects::combined_explosion_baked::CombinedExplosionBaked, Effect};

let placement = Transform::from_translation(impact_point);
commands.spawn_scene(bsn! {
    ~{placement}
    @{Effect::new(CombinedExplosionBaked)}
});
```

Use `CartoonExplosionBaked` in the same call to play the mesh track.
The Combined sequence occupies 124 MiB decoded and is shared across instances.
