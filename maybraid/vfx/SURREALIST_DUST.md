# SurrealistDust recipe

`SurrealistDust` composes one existing-format volume asset with repeated runtime
particle bursts. It adds no renderer, shader, animation format, particle cache,
`DustGrains` composition, or resource compilation step. The shared volume is unlit;
directional density shading is not part of this recipe or its foundation.

```rust
use bevy::prelude::*;
use maybraid_vfx::{ScalarCurve, SurrealistDust};

let mut dust = SurrealistDust::default();
dust.radius = 0.8;
dust.body = dust.body
    .with_tint(Color::linear_rgb(0.5, 0.35, 0.2))
    .with_opacity(0.9)
    .with_density_multiplier(1.2)
    .with_opacity_curve(ScalarCurve::smooth(1.0, 0.0).during(0.5, 1.0));
dust.grains.count = 5; // Per burst: 3 × 5 = 15 particles before instance intensity.
dust.grains.direction = Vec3::X;
dust.grains.speed = Vec2::new(0.3, 1.0);
dust.grain_bursts = 3;
dust.grain_delay = 0.15;
dust.grain_interval = 0.2;
```

The entire composition is ordinary Rust:

```rust
let body = EffectLayer::volume_flipbook(self.body.clone())
    .with_name("baked rolling cloud")
    .into_group();
let grains = self.grains.clone().layers()
    .repeated(self.grain_bursts)
    .staggered(self.grain_interval)
    .delayed(self.grain_delay);
EffectLayerGroup::from_groups([body, grains]).scaled(self.radius)
```

The default is four bursts of seven particles, delayed by 0.2 seconds and spaced
0.3 seconds apart. Zero bursts or zero particles removes the grain layers. Radius
scales body geometry and the complete local particle setup once; root transforms
apply afterward. Use ordinary `Effect::new(dust)` and `VfxSpawn` for per-instance
seed, tint, intensity, and playback settings. Each instance has its own clocks;
immutable textures and shared Hanabi effect assets are reused.

## Static data versus runtime controls

The density file is the **whole rolling cloud** baked from one seed-13 reference
performance. Its internal structure and motion are fixed. It is not a collection
of independently movable puffs. Runtime tint, extinction, opacity, playback, and
placement can change its appearance, but do not simulate new fluid motion or
collision response. The normalized opacity curve uses the actual manifest
lifetime and multiplies the baked end-fade.

Grains remain dynamic: count, position/velocity distributions, gravity, lifetime,
size, color, seed, and burst choreography are Rust parameters. The simplified
ballistic grains approximate the reference style; they are not exact playback of
the original flow-guided trajectories. There are no exported particle tracks or
one-effect-asset-per-grain resources.

The 48 volume textures retain the original 96 MiB decoded footprint as a fidelity
baseline for review. See [density provenance and local tools](../../../bin/vfx/SURREALIST_VOLUME.md).
Only packaging/validation scripts are retained; historical whole-scene capture
helpers are linked at their immutable original commit.

## Migrating the earlier contribution

Replace `SurrealistDust::compile(app.world_mut())` with
`SurrealistDust::default()` or a Rust-configured value as above. The recipe no
longer prebuilds a resource for each recorded grain. There is no generated
`grains.rs`, bespoke grain-composition type, or `.with_illumination(...)` setting.
Existing root placement and playback APIs remain the same.

## Preview and validation

```sh
cargo run -p vfx-playground -- show surrealist-dust --seed 13
cargo test -p maybraid-vfx --lib effects::surrealist_dust
cargo test -p maybraid-vfx --test surrealist_volume
python3 bin/vfx/check_surrealist.py
cargo run -p vfx-playground --example surrealist_instances -- /tmp/surrealist-instances
```

The preview registers at ground level. Pause, step, reset, solo/mute, reload, and
cancel use the existing playground workflow. The native probe writes screenshots
and state snapshots for two transformed instances with different playback speeds,
cancellation of one instance, cancellation of both, and natural completion. It
checks independent clocks, a shared density asset, and cleanup while preserving
an unrelated entity. It waits for GPU screenshot readbacks and requires a visible
scene-pixel difference between the active and cancelled states; a blank effect
cannot pass on lifecycle checks alone. Probe errors return a nonzero process status. This is a rendering/lifecycle smoke test, not a hardware
performance measurement. Validation results should state the actual renderer used.
