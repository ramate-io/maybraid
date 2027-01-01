# Kin in Maybraid

The [first studies](../README.md) introduced five terrestrial species and the separate Bikanwarda encounter. The four groups here add the remaining 21 terrestrial species and both fish. Each of the 28 species in the character picker has three looks. Bikanwarda keeps its own encounter and scale.

## Blender plates

| Group | Portraits | All three looks | Included species |
| --- | --- | --- | --- |
| [Uprights](uprights/uprights.png) | [Heads](uprights/uprights-faces.png) | [15 figures](uprights/uprights-range.png) | Brodler, Dui, Lero, Spibmom, Tuberwaber |
| [Birds](waders/waders.png) | [Heads](waders/waders-faces.png) | [24 figures](waders/waders-range.png) | Chupri, Kaller, Kappler, Kispar, Lidder, Tapp, Tipple, Topple |
| [Four-footed forms and Thumplus](beasts/beasts.png) | [Heads](beasts/beasts-faces.png) | [24 figures](beasts/beasts-range.png) | Brenal, Caole, Claber, Croconot, Hars, Sonyak, Ylter, Thumplus |
| [Fish](shoal/shoal.png) | | [6 figures](shoal/shoal-range.png) | Grener and Mistler |

![Five upright faces](uprights/uprights-faces.png)

The Blender pages frame each figure independently. The first look appears on the group sheet and the second in the portraits. Portrait cameras use the highlights of the eyes as landmarks. Set the **Portrait frame** shape keys to zero when reframing the editable scenes. The range sheets show each model in full.

## In the game

![The five upright studies at game scale](engine/kin-scale.png)

[Equal-height comparison](engine/kin-cast.png) · [Birds](engine/kin-brood.png) · [Quadrupeds](engine/kin-low.png) · [Water forms](engine/kin-river.png)

[All 26 terrestrial species as standalone actors](engine/kin-solo.png) · Captured in the crowd example with `CROWD_SOLO=1`. Each portrait uses a camera fitted to its subject.

These captures use the Bevy character playground. The camera looks along the characters' forward axis with a small turn for each figure. The scale comparison fits the new mesh between the feet and the top of each default recipe's preview hull. Silhouette widths, tail reach and collision extents need review before rigging.

Run from the Maybraid repository root.

```sh
cargo run --locked -p character-concepts-playground --example kin -- --verify --fit
cargo run --locked -p character-concepts-playground --example kin -- --species brenal,sonyak,ylter --member 2
cargo run --locked -p character-concepts-playground --example kin -- --species lero --stock
cargo run --locked -p maybraid --bin maybraid
```

The first command loads all 84 runtime GLBs and shows five species. Use `--member 0`, `1` or `2` to select a look. Omit `--fit` to compare default hull heights. Add `--output /tmp/kin.png` to capture and exit. Use the picker label `ylter` for the Rust variant `Yilter`.

Discovery uses all 26 land species in the [Kin crowd renderer](../../../../../../world/layers/mobs/characters/generated/README.md). See [the game guide](../../../../../../game/README.md) for the route from Home. The Bikanwarda encounter and aquatic spawning retain their existing behavior.

## Playable Kin

![Five playable Kin in the character gallery](engine/kin-players.png)

[**Brodler in Discovery**](engine/kin-brodler-world.png) · [**Everyday outfits**](engine/kin-everyday.png) · [**More fits**](engine/kin-textiles.png)

The creator, saved portraits and world player share the same appearance path. The seven travelers use the original painted GLBs. Each has three variants. Brodler horns, Dui nose, Lero snout and the other species’ face selectors choose a variant. The accompanying choices adjust muzzle length, pigment and iris color where supported. The controls expose a subset of the older construction tools. Each variant still has its own sculpted head and adornments.

The player host supplies just the armatures. The existing motion mailbox drives the Kin GPU skin. Each traveler file begins with `FIT2` and a little-endian u32 vertex count. Twenty bind pivots precede eight bytes of joint indices and weights per vertex, then one region byte per vertex. The GLB vertex order must match. Four indexed parts follow in order — Reed collar, Cicada shoulder wrap, shared sash and Cicada hip panel. Regenerate the files with the code when changing this layout.

Reed has a flax V collar, a small enamel pin and banded shorts. Cicada has an angled wrap, a higher hem and a pleated side panel over trousers. The fitter samples each torso and the tops of the thighs. Braidman uses the same cuts on the modular body. The equipped pieces share one skinned mesh. Bind-space hem details stay anchored as the wearer moves.

Rebuild after editing the source GLBs. Run from the repository root with NumPy installed.

```sh
python3 maybraid/art/characters/ford/wash/kin/travelers.py
python3 maybraid/art/characters/ford/wash/kin/travelers.py --check
python3 maybraid/art/relics/everyday.py
```

Reed pairs a tank with shorts. Cicada pairs a cropped wrap with trousers. Both are common cloth and each piece can be equipped independently. Braidman uses dedicated mesh parts. The other species reuse the painted underlayers, with species-specific fits and dyed hems. Their more elaborate outfits retain each sculpt’s signature outerwear. Starter and loot rolls use weights of 4 for common cuts, 2 for uncommon cuts and 1 for rare cuts. The starter first draws one lower and one upper, then picks a different extra piece. Rarity adds no stat multiplier.

## Modular Braidman

[parts.py](../parts.py) packs 16 weighted parts into a common bind space. It checks the source GLBs and weights, uses one fixed height across the hair variants and records three wash coefficients for each dyeable vertex. Run `python3 maybraid/art/characters/ford/wash/kin/parts.py --check` after rebuilding. The game needs only the packed data, with no runtime Python dependencies.

The [recipe](../../../../../../world/layers/mobs/characters/lib/src/kin/recipe.rs) persists the face, hair, cape, optional clasp and eight sRGB triples on the Braidman appearance. An absent recipe preserves the classic editor. The editor can vary face features, hair and build separately. By default the bag supplies the worn upper and lower cuts. Explicit styling overrides take precedence per layer.

[Assembly](../../../../../../world/layers/mobs/characters/lib/src/kin/parts.rs) uses one indexed mesh per shape. The cache retains up to twelve recently built shapes plus any still in use. Color edits leave the mesh and working pose intact. The shared storage buffer holds twenty transforms and eight linear RGB colors per modular actor. The editor, gallery, Home and player read the same recipe. Generated Braidman NPCs select repeatable example recipes and use the same assembly path.

## Live poses

Braidman, Hars and Chupri each have three weighted looks. Use the character playground to compare the same clip changes on the Kin and stock assemblies. The five-second loop samples idle, walk or trot, run or gallop, and a wave, leap pose or wingbeat. The actors stay on their marks.

```sh
cargo run --locked -p character-concepts-playground --example kin -- --motion --fit
cargo run --locked -p character-concepts-playground --example kin -- --motion --fit --stock
cargo run --locked -p character-concepts-playground --example kin -- --species braidman --member 2 --fit --frames /tmp/kin-braidman
```

The example controls the clip and sample time through `AnimRefRoot` and `AnimProgress`. In Discovery the normal character systems own these values. Both paths share the same [preview plugin](../../../../../../world/layers/mobs/characters/lib/src/kin.rs).

1. [weights.py](../weights.py) assigns bind pivots and weights once for each exported mesh. Run `python3 maybraid/art/characters/ford/wash/kin/weights.py --check` from the repository root to verify all nine files. Rebuild the bindings after any vertex order or geometry change. Each `.weights` file starts with 20 XYZ pivots in model space, little-endian f32. Each vertex then has four unsigned byte indices and four unsigned byte weights summing to 255.
2. The original V0 animation system evaluates clips, crossfades, armature offsets and item overlays. [pose.rs](../../../../../../world/layers/mobs/characters/lib/src/kin/pose.rs) reads the resulting indexed working pose in PostUpdate. It maps rotations relative to the imported rest pose onto the new joint pivots. The coat hem shares thigh weights. Cape, braid and tail movement is derived from the sampled pose.
3. [runtime.rs](../../../../../../world/layers/mobs/characters/lib/src/kin/runtime.rs) respects the mailbox budget, reuses held poses and packs 20 matrices per actor into one shared buffer. A mesh tag identifies each actor's offset. The shader [skin.wesl](../../../../../../world/layers/mobs/characters/lib/src/kin/skin.wesl) blends the joint transforms on the GPU. No frame caches, Python process or extra joint entities are used at runtime.

**Review limits.** These nine looks use the existing preview entity and retain the original assembly, including its bones. This is not a crowd benchmark. The preview uses an unlit material without a shadow or depth prepass. It requires vertex-stage storage buffers. The measuring staff is weighted to the hand and belongs to the look. Gameplay weapon fitting, cloth collisions, full terrain foot locking and exact contact through extreme poses remain open. The other 25 species still use the static preview.

## Rebuilding and restyling

The runtime files are in [assets/characters/kin](../../../../../../assets/characters/kin). Rebuild them with Blender 4.3.2 and Python 3 with NumPy. The existing Thaw library supplies the pilot clothing and accessories.

```sh
bash maybraid/art/characters/ford/wash/kin/rebuild.sh --render
```

Omit `--render` to skip the plate renders. Source recipes and grouped kits keep separate nodes and named pigments. Use a copy of a recipe for new looks, since the generators recreate the numbered defaults. For example, in `art/characters/ford/wash`, change `swap.coat` in a copy of the Lero recipe to `Lero.coat.2` and run the composer.

```sh
python3 kit.py /tmp/lero.json /tmp/lero.glb --library kin/atlas/uprights/library
python3 -c 'from pathlib import Path; from kin.bake import bake; bake(Path("/tmp/lero.glb"), Path("/tmp/lero-preview.glb"))'
```

The bake applies transforms, remaps indices at pigment boundaries and encodes the wash as vertex colors in one unlit primitive. The runtime GLB keeps the source recipe and an index range for each slot and pigment in glTF extras. Use the source parts for editing. Geometry faces +Z with Y up, feet at zero and unit vertical span. No camera, light or Blender shader nodes are required to load the baked result.

## Next checks

Before replacing the standard assembly, compare weapon grips, contact on slopes, garment clearance, LOD transitions and the cost of both assemblies in a representative crowd. Keep each new species behind the preview switch until its bind and gait have been reviewed.
