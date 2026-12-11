# Shared mesh appearance

`MeshPart::new(mesh, duration)` renders a single mesh on its layer host, without
procedural placement or animation. `mesh` accepts an asset path or `MeshRef`.
The existing lobe constructors continue to use their original explosion material
and motion; a new single mesh does not inherit those behaviors.

```rust
let surface = ToonDissolve {
    noise: DissolveNoise {
        // Convert mesh-local centimetres to the mask's metre-based coordinates.
        mask_from_mesh: Transform::from_scale(Vec3::splat(0.01)),
        ..default()
    },
    ..default()
};
let layer = EffectLayer::mesh(
    MeshPart::new("geometry/shape.glb#Mesh0/Primitive0", 2.0)
        .with_surface(surface)
        .with_dissolve(0.25),
);
```

The shared runtime resolves geometry, waits for readiness, creates per-instance
material state, advances `VfxLayerLife`, and cleans up the layer. It preserves
the layer transform; root and layer transforms apply through the hierarchy once.
The first visible sample has age zero, including when a delayed mesh loads late.
Independent instances share geometry and retain their own material controls.

## Typed controls

`ToonDissolve` holds the artistic world-space light direction, two band
thresholds, three linear/sRGB colors, and `DissolveNoise`. Defaults are neutral:
upward light, grayscale bands, identity mask mapping, and one unit-frequency
noise octave. No effect palette or motion preset is embedded in the renderer.

`DissolveNoise` exposes:

- `mask_from_mesh: Transform`: maps **mesh-local rest positions** into mask
  coordinates, independently of scene placement and animation.
- `octaves: [NoiseOctave; 2]`: each has an explicit `frequency`, `weight`, and
  `offset`. The second octave defaults to zero weight and is not evaluated.
- `seed: u32`: an authored salt combined with the resolved instance seed.

Each octave samples `mask_position * frequency + offset`. Positive weights are
normalized together; zero/invalid weights fall back to the first octave. The
fixed integer hash, octave-decorrelation salt, and quintic interpolation are
documented algorithm constants. They do not specify an effect's frequency,
palette, scale, or lifetime. All settings share one GPU uniform binding.

`MeshDissolve` is a separate normalized runtime scalar: zero retains the complete
surface, one discards it, and intermediate values threshold the seeded mask.
It is not opacity and does not choose a timeline. A composition may update this
component from its own normalized envelope before `sync_mesh_dissolve`; it does
not need to obtain or mutate rendering handles. The appearance contains no
curve or effect clock. `ToonDissolveMaterial::set_dissolve` exposes the same
contract for direct material users.

## Rendering choice

This is a mesh surface, separate from the existing capture-plane and animated
density renderers. Capture flipbooks already contain projected RGBA appearance;
volume flipbooks contain scalar density. Neither current asset contract supplies
a rest-space mask for independently moving mesh geometry. A dedicated baked mask
could replace the procedural field later, with its own mapping and sampling
tradeoff; it would still require consistent color/depth coverage.

Forward and prepass shaders share vertex placement and the coverage predicate.
Retained fragments are opaque and write depth; discarded fragments contribute
neither color nor depth. Cameras need `DepthPrepass` when other effects consume
scene depth. Mesh normals drive the toon bands. Palette/tint alpha is ignored,
and instance tint/intensity multiply palette RGB. Lighting is an artistic
direction rather than Bevy scene lighting; shadows are disabled.

The material and shared coverage implementation build on
[#1663](https://github.com/ramate-io/maybraid/pull/1663), with artistic choices
moved into explicit typed settings. There is no mesh-clip player, sampled pose
format, or effect-specific renderer in this foundation.

## Playground fixture

```sh
cargo run -p vfx-playground -- show toon-surface --seed 7
```

Three procedurally created meshes show normalized dissolution 0, 0.5, and 1
against backing geometry, with depth and normal prepasses enabled. The fixture
uses a small Rust recipe with no production artwork and exercises `MeshPart::new`.
Use `view 3 2.5 7` to frame the full comparison, then the shared `solo`, `mute`,
`reset`, and screenshot commands to inspect it.
