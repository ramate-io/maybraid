# Cartoon dust recipe

`CartoonDust` is a Rust preset over shared `MeshPart`, `LayerMotion`,
`LayerVariation`, and `ScalarCurve` APIs. It has no effect-specific shader,
update system, animation asset, or reference-motion player.

```rust
let recipe = CartoonDust {
    count: 24,
    radius: 1.3,
    strength: 1.4,
    direction: Vec3::new(0.4, 0.0, -0.2),
    duration: 1.6,
};
let layers = recipe.layers().translated(contact_position);
```

| Control | Meaning |
| --- | --- |
| `count` | Total bodies: up to two central, two trailing when count is at least five, and the remainder in a ring. Zero disables the recipe; maximum 64. |
| `radius` | Scales geometry, placement, and travel together; clamped to 0.001–100. Root transforms apply afterward. |
| `strength` | Multiplies radial travel and directional displacement, clamped to 0–10. Zero stops travel; growth and dissolution still play. It does not control brightness or replace `VfxSpawn.intensity`. |
| `direction` | Additional recipe-local displacement by the end of travel, multiplied by strength and radius. Length is capped at 100. Seeded yaw jitter adds a small directional variation. |
| `duration` | Reference seconds, clamped to 0.01–60. Central and trailing groups expire earlier; instance playback changes the shared clock speed. |

Every body is an immediate mesh layer. **All geometry must be ready before
playback begins.** Births are scale-curve windows: bodies have zero scale before
their birth, then grow, travel, and dissolve over their own lifetimes. This keeps
the default composition synchronized on cold asset loads. Placement, yaw, and
size variation use the common instance seed; `--seed 13` repeats that variation.
Changing the recipe affects future instances.

## Art and provenance

The recipe cycles the existing `Shoulder.glb`, `Column.glb`, and `Swept.glb`
under `maybraid/assets/vfx/dust/bodies`. Their SHA-256 hashes match
[`body_assets.json`](../assets/vfx/dust/bodies/body_assets.json). The upstream
delivery and deduplicated originals are pinned in
[`reference.lock.json`](../assets/vfx/dust/reference.lock.json) at
[`75e21c0d`](https://github.com/mosb2bls/maybraid_VFX/commit/75e21c0d5a3a40d954bcee4ea16c2892ea3ae72d).
No copies, density grids, or deformation tables are loaded by this recipe.

Palette, light direction, noise frequencies/weights, body proportions, and the
central/ring/trailing arrangement take their art direction from that delivery.
The recipe explicitly sets these values on the general mesh surface; they are
not defaults of the renderer.

This is an approximation of the landing shown by [#1663](https://github.com/ramate-io/maybraid/pull/1663),
not a frame-exact port of its archived motion. It uses evenly spaced rings,
cyclic mesh choices, fixed group expiry times, and independent trailing bodies.
Shared scalar curves replace weighted angular sectors, sampled lifetime/mesh
selection, parent-following trails, separate vertical curl/stretch, and the
reference's tiny nonzero birth scale. The shared normalized dissolve contract
also replaces the old threshold overshoot. These choices keep the recipe short
and editable without adding cloud-specific runtime machinery.

Preview with `cargo run -p vfx-playground -- show cartoon-dust --seed 13`.
The usual orbit, pause, step, reset, solo/mute, scale, and playback controls
use the existing playground/runtime paths.

`cargo run -p vfx-playground --example cartoon_instances -- /tmp/cartoon-probe`
captures two transformed instances with different playback rates. The native
probe checks shared geometry, distinct material handles and clocks, cancellation
isolation, natural expiry, and material release; it writes a screenshot and a
PASS result to the chosen directory. It requires a working graphics backend.
