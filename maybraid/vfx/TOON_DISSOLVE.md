# Toon/dissolve mesh surface

`ToonDissolve` describes three color bands, their thresholds, and an artistic
world-space light direction in Rust. `ToonDissolveMaterial` realizes that style
for a mesh; it does not prescribe animation or require an animation asset.

## Why this is separate from flipbook playback

The source data determines which renderer is needed:

| Input | What is already baked | Runtime work |
| --- | --- | --- |
| [`FlipbookManifest`](lib/src/parts/packaged/manifest.rs) | Projected color and alpha at capture views and times | The existing card renderer samples and blends those images. It already reproduces any dissolution captured in their alpha. |
| [`VolumeFlipbookManifest`](lib/src/parts/packaged/volume_flipbook.rs) | An animated R16Float density grid | The existing volume renderer integrates density along a ray. Its contract has no mesh-rest mask or surface palette. |
| GLB mesh with `ToonDissolve` | Geometry and normals | This surface computes color bands and which mesh fragments survive the current cutoff. Rust can move each mesh and control its seed and dissolve timing independently. |

The cartoon landing takes the third path. Its minimum assets are mesh geometry;
there is no flipbook supplying its final appearance. Even the original #1663
mesh clip stored poses and scalar cutoffs, not a color/coverage image. A cutoff
alone cannot say *where* holes appear on the mesh.

`common.wesl` supplies that missing field: it interpolates seeded lattice values
in mesh-rest coordinates, combines two noise scales, and retains a fragment when
the result exceeds the cutoff. The field is static for each seed; only the
cutoff changes over time. Palette and light uniforms are separate Rust-authored
appearance controls. The same coverage predicate is shared by color and depth
passes so a hole cannot leave an invisible depth occluder.

A per-lobe capture flipbook could instead bake that appearance while Rust still
controls lobe placement and playback. It would use the existing card renderer
and would not need this noise shader, but it would reproduce capture-plane
appearance/depth rather than the moving mesh's surface. The current RGBA atlas
does not include a mapping from arbitrary mesh-rest positions to coverage.

Alternatively, a dedicated mesh-rest noise texture could replace the procedural
field while retaining dynamic cutoff timing. That would add an asset, texture
sampling, coordinate mapping, and a choice of how seeds vary the pattern; it
would still need matching color/depth masking. This implementation preserves the
reference's seeded pattern without that additional baked asset. It is not a
requirement that future mesh surfaces use procedural noise.

The existing explosion-lobe material also contains noise, but uses a different
hash/interpolation and transparent blending with depth writes/prepass disabled.
Substituting it unchanged would alter both the dissolve pattern and occlusion.
The shared Bevy mesh transforms and normal conversion are already reused here;
no additional flipbook loader or general noise abstraction is introduced.

## Rust appearance and timing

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
