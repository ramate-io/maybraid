# Skill maps

Equip a spatial map in Discovery. **Hold RB or V** to raise the field around
the character. Move and look normally. Run through a gold seal to cast in
your facing direction. The corner map stays visible with the rest of the HUD.
While projecting, its hold hint shows the number of unspent power seals.
Release to hide the field and stop contact. LB+RB remains the Tanzer chord.

## Activation and reset

Each press places the same pattern at your current position. Release and
re-press preserve spent seals. Walking three metres beyond the radius also
recentres the pattern. A blue eddy triggers Debraid, restores the seals and
locks projection briefly. A continuous hold raises the refreshed field when
the lock expires. Look and movement sticks do not pan a hidden cursor.

Fireball, Dumbwave, Rockadder and Cosimo share a 16×16 grid. The item seed
and skill kind choose a radius from 12–22 m, biased toward shorter walks,
and a separate target of 8–22 powers. Four opening seals flank the 5×5 land
clearing. Extra powers follow peaks in a folded noise field that grows more
asymmetric near its edges. No powers touch, even diagonally, and each has
dry cardinal neighbours. The inventory art, corner HUD and projection use
the same cells. A numeric `MAYBRAID_SKILL_CLOUD` overrides radius only
(clamped to 12–60 m). The hold is always required.

The square grid projects to a disc, preserving bearings. The corner camera
tracks the inverse projection. Published ground samples determine orb height.
The CPU sweeps each step against the world centres, taking the first contact.
A displacement over 12 m in one frame tests only the destination. Releasing
the hold prevents movement through a hidden field from claiming anything.

One mesh per projected session draws the glyphs, halos and animated dust.
The same mesh is reused on later holds. Each contact has two marker quads
and up to 64 decorative particles, with a shared budget of 4,096 particles
per field. The shader draws the fog in the map's ground pigment. Spent
seals and cells awaiting terrain are hidden. Only marker centres trigger
gameplay. No individual particle has an ECS entity or a collider.

## Rockadder Feed

The timed feed stays in the corner. Holding RB or V starts its phrase.
Release pauses it and the next hold restarts from the first prompt. Flick
either stick in Laufer or use Tanz gestures in Tanzer, returning to rest
between flicks. The eight prompts are spaced 0.75 seconds apart with a
0.22-second tolerance on either side. Timing lives in `src/feed.rs` and
presentation in `src/feed_view.rs`.

## Art and verification

The inventory icon places its inscription over the seeded terrain. To
inspect the catalog, run `cargo run -p maybraid-skill-map --example rune_gallery`.
Regenerate the glyphs and fallback firearm with
`node maybraid/art/relics/seals.mjs` and Inkscape. The old lens example
and its captures are standalone art references, outside gameplay.

```sh
cargo test -p maybraid-skill-map --lib --release --locked
cargo test -p character-items --lib --release --locked
```

## Cast effects

`SkillMapPlugin` installs `SkillEffectsPlugin` to resolve the four spatial
claims. The example installs just the latter and supplies scripted claims,
a Kin model, the threat message queue and a fixed collider for Fireball.
Its camera, lighting and courtyard exist only in the example. Cosimo's
model follows the launch velocity analytically in the absence of a player
controller.

```sh
CAST_DIR=/tmp/maybraid-casts cargo run --locked -p maybraid-skill-map --example cast
```

Set `CAST_SHOULDER=1` for the closer view, `CAST_WIDTH=960` for smaller
stills or `CAST_FILM=1` for every frame at 24 simulation steps per second.
`CAST_POWER` sets the first power and `CAST_ONLY=1` stops after that cast.
For a plan view of Rockadder’s outward ripples, use a fresh directory
and the overhead camera.

```sh
CAST_DIR=/tmp/rockadder CAST_OVERHEAD=1 CAST_POWER=Rockadder CAST_ONLY=1 CAST_FILM=1 \
  cargo run --locked -p maybraid-skill-map --example cast
```

The mesh tables in `src/wavefront.rs` define a fixed number of strips and
segments per effect. Their brush numbers correspond to `src/wavefront.wesl`.
A mesh tag carries the start time so repeated casts reuse the same material.
The GPU animates all strokes. The CPU retires each layer and handles contact.

Rockadder uses one opaque mesh for 204 columns in 12 staggered rings
and 24 small shards. Columns alternate between three and four box slots
(714 total). The vertex shader fills each column from the ground up,
then lowers it from the top down. A second transparent mesh carries
the mosaic and 72 glints. The pattern stays fixed as the circular front
reveals the tiles. Steep slopes can obscure this horizontal layer.

The leading edge reaches 20 m in 0.7 seconds, matching the hit volume.
The stacks reach full height about 0.08 seconds after the edge passes.
Two smaller visual echoes follow at 0.30 and 0.60 seconds. Each target
can be hit once per cast.

Dumbwave and Cosimo each use one transparent layer. Fireball
keeps its damage beads, adds a 64-slot Hanabi emitter and a corona, and plays
one burst at the first contact of the head. Its expanding ring deals no
additional damage. These budgets are per cast, separate from the field.
