# Procedural landing composition

`LandingLobes::layers()` combines three geometry references, procedural motion,
and a Rust-configured surface. The shared `MeshPart` runtime resolves geometry,
waits for readiness, samples the instance seed, and advances each body's clock.
No animation clip or offline assembly is needed.

```rust
let landing = LandingLobes {
    motion: LandingMotion {
        count: 24,
        radius: 1.3,
        strength: 1.4,
        direction: Vec3::new(0.5, 0.1, 0.0),
        duration: 1.6,
        ..default()
    },
    ..default()
};
let layers = landing.layers().translated(contact_position);
```

Defaults reference the existing Shoulder, Column, and Swept GLBs. Override
`meshes: [MeshRef; 3]` to use another compatible geometry kit. Appearance is
`surface: ToonDissolve`; its palette, thresholds, and artistic light direction
are independent of motion. Motion is a focused analytic mode, not a general
animation graph or a renderer for one named effect.

| Parameter | Meaning |
| --- | --- |
| `count` | Total bodies, including central and trailing bodies; 0 disables the composition, maximum 64. |
| `radius` | Uniform multiplier on geometry and the radial arrangement, separate from root/layer placement. |
| `strength` | Multiplier on radial travel from each initial radius; 0 removes outward travel. |
| `direction` | Additional local displacement by the end of travel, multiplied by strength and radius. This is a displacement vector, not a normalized heading. |
| `duration` | Authored seconds; instance playback controls how fast its clock advances. |
| `dissolve_offset` | Shift to the normalized start of dissolution; the terminal surface remains fully removed. |

These are per-spawn controls. Editing a recipe does not patch existing entities.
The resolved instance seed controls placement, mesh selection, birth/lifetime,
size, curl, yaw, and dissolution; it is sampled once, not every frame. Bodies
remain hidden until their local birth time. Pause/step and cleanup use the same
host lifecycle as existing parts. Root and layer transforms are applied through
the hierarchy exactly once.

Each mesh-variant layer waits for the entire three-mesh kit. Delaying the
composition therefore keeps its variants synchronized even when geometry loads
at different times after the root's clock has started. Materials are realized
before the first motion update.

## Reference art tuning

The private [`tuning.rs`](lib/src/compositions/landing_lobes/tuning.rs) keeps the
reference artwork's values together: `CentralPuff` controls the compact impact
center, `RingPuff` controls the outward bodies, and `TrailingPuff` controls their
smaller followers. `Variation { base, span }` means `base + span * random`, not
minimum/maximum endpoints. Distances use unscaled local mesh units; scale values
are dimensionless, and angles use radians except the explicit `yaw_offset_pi`.
Birth and lifetime tuning are fractions of the reference effect's 1.05 seconds.

`AgeEnvelope` describes animation within each body's own lifetime: travel,
growth, height recovery, curl, yaw, and dissolution. Its times are normalized
fractions, not seconds. `LandingMotion::duration` stretches the reference clock;
`radius` scales both geometry and placement afterward. Recipe-facing controls
remain the small `LandingMotion` type above.

Hash salts, mixer coefficients, random-channel slots, and virtual sampling IDs
in [`motion.rs`](lib/src/compositions/landing_lobes/motion.rs) define seeded
compatibility rather than art direction. Keep those identities and f64 arithmetic
ordering stable when editing the profiles. The smoothstep and cubic ease-out
coefficients are interpolation formulas, not additional tuning parameters.

## Provenance and review

The default 16-body motion preserves the analytic formulas from
[`070e97`](https://github.com/ramate-io/maybraid/commit/070e97eed4d94c8c06377c2286ce89895d38d696),
which [#1663](https://github.com/ramate-io/maybraid/pull/1663) sampled into a
240 Hz clip. The compact test fixture checks selected bodies and total live
counts at seven ages across three seeds against that original reference.
It is test-only data, not a runtime animation dependency. No capture scripts,
mesh-clip loader, or exported motion tracks are required for new recipe variants.

```sh
cargo run -p vfx-playground --example landing_motion -- show landing-motion --seed 13
```

Use `show landing-directed --seed 13` to compare a changed count, radius,
direction, strength, and duration using exactly the same mesh assets. Existing
pause, step, reset, solo/mute, and playback commands remain available. This
example isolates the composition; the named CartoonDust recipe is a separate
integration.
