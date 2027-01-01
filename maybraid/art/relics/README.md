# Relics • first studies

Run these commands from the workspace containing the `maybraid/art` directory. Blender 4.3.2 renders each sheet in Cycles. The script also writes a packed Blender scene, a JSON slot inventory and a glTF binary for each design. The wardrobe uses the three Braidman studies in `art/characters/ford/wash/kin/models`. The two fonts ship with the source kit.

```sh
blender -b --factory-startup --python-exit-code 1 -P maybraid/art/relics/atelier.py -- wardrobe proofs
blender -b --factory-startup --python-exit-code 1 -P maybraid/art/relics/atelier.py -- arsenal proofs
blender -b --factory-startup --python-exit-code 1 -P maybraid/art/relics/atelier.py -- fittings proofs
blender -b --factory-startup --python-exit-code 1 -P maybraid/art/relics/atelier.py -- builds proofs
node maybraid/art/relics/seals.mjs
```

The last command uses Inkscape to regenerate the five transparent skill marks. It writes PNGs to `maybraid/assets/skill-map` and updates the rune functions in `maybraid/items/skill-map/src/runes.wesl` from the same strokes. The tile and world cloud materials both import these functions.

## Recombining the studies

Each GLB contains one design at the origin. Read the `slot` custom property on mesh nodes. Group by slot to swap components or use the material colors to establish a new dye scheme. For example, Vesper's veil, hood and shawl are independent of the belt. Thorn separates the gorget, pauldrons, thorns, cuirass and tassets. The small rings in Argent share a single mail mesh. Each weapon keeps the grip and ornament separate where present. Quarry, Nautilus and Comet carry emissive materials.

Use the Blender scenes for the painted finish. GLBs use portable physically based materials. The inventory slot names here describe art and carry no gameplay stats.

### Recipe plates

Copy `maybraid/art/relics/fittings.json`, edit it, and append its path after `-- fittings proofs` in the Blender command. Give each design a unique alphanumeric name. Each row fits three designs. Use a separate output directory for each batch. Source recipes and the generated inventory both use the name fittings.json, so keep the output outside the source directory.

- Choose a top and bottom independently from Vesper, Thorn, Barley and Kestrel. The top owns the upper layers and the mannequin. The lower pattern owns belt, buckle, trousers and boots. Meridian and Argent remain full garments because their hems cross the waist.
- The current fit is Braidman. Other species fail before that outfit is built. The four chest and belly sizes are `slim`, `regular`, `full` and `large`. The builds plate uses the same wearer's profile for all four examples. Its Blender falloff follows the character mesh cache in `kin/parts.rs`. Keep those two implementations together when changing the profile.
- Pipit, Spaniel and Quarry supply frames and barrels. All six original weapons can donate a grip. The guard travels with the grip. A graft seats at an authored mount. A short barrel fits at the nose of a long handguard. Each assembled GLB has child nodes with `extras.socket` set to `grip`, `barrel` and `muzzle`. Read the exported transforms for glTF Y-up coordinates. The manifest lists the Blender Z-up positions.

### Fit policy

The game resolves **Worn** from `ClothingKind` by layer for Kin Braidman.
The saved editor offers the four fittings as cosmetic overrides.
Other skeletons keep their existing fits until a compatible cut is authored.
The source designs beyond these fittings remain Blender studies.

## Runtime exports

From the repository root, use Blender with glTF support and Node with Inkscape.

```sh
blender -b --factory-startup --python-exit-code 1 -P maybraid/art/relics/runtime.py
node maybraid/art/relics/seals.mjs
node maybraid/art/relics/hud.mjs
```

The runtime exporter writes eight weighted parts to `assets/characters/kin/braidman.wear`
under Maybraid. Order is Vesper, Thorn, Barley, Kestrel, alternating top and
bottom. The kit loader appends these to the original 16 slots. The chest,
pelvis, head and legs drive the surface through the existing skin palette.
The baked ornament colors are fixed. The underlying Kin layers still take dyes.

Sandpiper, Tern and Redstart each export a receiver and barrel to
`assets/items/guns/relics`. The receiver and barrel are normalized to the
game sockets. The frame and grip share the receiver mesh. Run
`python3 maybraid/art/relics/optics.py` from the repository root to rebuild
the open and scoped sight meshes for each finish. They attach independently
at `sight_socket`. Leskop rolls use the scope. Holorand and bare rolls use
the open sight. Both leave the middle clear for the gameplay reticle. All
three parts retain their GLB materials in Discovery.

After changing a receiver, barrel or sight, run
`python3 maybraid/art/relics/profiles.py` with Pillow installed. The script
projects the same three GLBs in their bind pose into six white HUD masks
in `assets/hud/firearms`. The HUD tints the selected profile at runtime.
Shaded inventory previews still use scene capture.

The design travels with the saved firearm spec and uses the
same component loader as the original kit. It leaves gameplay stats with
the original gun. The HUD script draws flat River inlays for the live meters,
map, weapon and movement state. Text and meter values remain UI nodes.

The editor measures the trigger and support sockets relative to the loaded
gun assembly. In play, the same two sockets on the held gun drive the
visible Kin hands. Each frame the palette solver bends the elbows around
the animated shoulders and clamps distant targets to arm length. The
underlying rig retains its own animation, recoil and projectile origin.

### Combat feedback

Run `node maybraid/art/relics/marks/mist.mjs` with Inkscape installed to
regenerate the three small reticle images and the animated incoming damage
strip in `maybraid/assets/hud/inlay`. The SVGs share a centered 36-unit
canvas. Leave the aim point on the origin. The strip faces up and contains
16 vertical frames at twice the HUD resolution. Each damage direction
uses one UI image, rotated toward the attacker.
