# Toon/dissolve mesh surface

`ToonDissolve` describes three color bands, their thresholds, and an artistic
world-space light direction in Rust. `ToonDissolveMaterial` realizes that style
for a mesh; it does not prescribe animation or require an animation asset.

```rust
let style = ToonDissolve::default();
let envelope = DissolveEnvelope { start: 0.55, end: 1.0 };
let mut material = ToonDissolveMaterial::from_spawn(&style, seed, &spawn);
material.set_cutoff(envelope.cutoff(age, duration));
```

The runtime owns the material handle and updates its cutoff. Each independently
animated instance needs its own material; immutable style values and mesh assets
can be shared. The envelope operates in normalized lifetime units, so playback
speed belongs to the clock that supplies `age`, not to the surface. It can also
be replaced by another procedural envelope or direct cutoff control.

The mesh's rest coordinates drive dissolution. Moving, rotating, or scaling the
mesh does not slide the noise across it. Forward and prepass shaders share both
the discard function and vertex placement. The alpha-mask pipeline is deliberate:
retained fragments are opaque and write depth, while removed fragments contribute
neither color nor depth. Use `DepthPrepass` on cameras where other effects consume
scene depth. Normal and motion-vector prepasses are supported by the shader.

This is stylized directional shading, not Bevy scene lighting. Shadows are
disabled. Palette/tint alpha is ignored, and instance tint and intensity multiply
the linear RGB palette. Meshes should have normals for the intended shading.

## Review fixture

```sh
cargo run -p vfx-playground --example toon_surface
```

The fixture uses the existing Shoulder mesh with rotation and nonuniform scale.
Left to right: fully retained, partly dissolved, and fully removed. Blue backing
geometry should remain visible through discarded fragments. Depth and normal
prepasses are enabled. This isolates appearance from effect timing and motion.

The material and shared shaders are extracted from
[#1663](https://github.com/ramate-io/maybraid/pull/1663), originally authored by
mosb2bls. The mesh clip format, loader, sampled pose tracks, and playback system
are intentionally not dependencies of this surface.
