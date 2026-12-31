# Skill maps

Skill-map items share one inventory slot and the existing Laufer / Tanz inputs.
Their category chooses either a spatial map or a timed feed. The original
Fireball, Dumbwave, Rockadder, and Cosimo maps use the same steering controls.

The four spatial maps reflect a seeded noise field across the axes. Beyond
42% of the half-width a second sample gradually breaks the symmetry. The
5×5 spawn clearing always opens onto four power cells, one just outside
each side. The same seed can therefore produce a different route from
earlier versions.

A floating dot and a swept stroke identify each skill. The inventory icon
lays the inscription over the actual seeded terrain. The same curves mark
live targets. Water has a cool recessed rim and a small eddy. View the inventory cameras with
`cargo run -p maybraid-skill-map --example rune_gallery`. Run
`node maybraid/art/relics/seals.mjs` with Inkscape installed to rebuild them.

## Rockadder Feed

`SkillMapSpec::new(SkillMapKind::RockadderFeed, seed)` selects the first feed.
It is included in the starter-map roll and uses Rockadder's mosaic materials
and shockwave effect. Its inventory and thumbnail identity is separate from
the spatial Rockadder map.

Follow the directional prompts toward the hit line. Holding RB starts the
phrase immediately; releasing pauses it, and holding again restarts from the
first prompt. Complete each flick by returning the stick to rest, using the
same input rules as the spatial maps:

- **Laufer:** hold the skill-map modifier (RB / keyboard V) to expand the overlay, then flick either stick.
- **Tanz:** hold the same modifier to expand the overlay, then use the existing Tanz stick gestures. Releasing RB collapses the map back to the corner. Tanz execution itself does not require the hold.

The eight prompts are spaced 0.75 seconds apart, accepting a matching flick
up to 0.22 seconds early or late. Successful prompts trigger Rockadder; missed
prompts pass without stopping the sequence. Holding a direction does not
count as repeated flicks. After the last timing window closes, a 1.5-second
pause leads into the same sequence automatically.

## Reading the map

The chart under the weapon silhouette and the full-screen view read the
same live map. Hold RB or V to expand it. A clear window keeps the world
visible. Flick toward the bright seals. Moving dots lead to up to four
nearby powers and the red brackets mark where contact triggers each one.
The guides skip spent seals and directions blocked by water. They show
bearings, so a distant seal may take several flicks to reach. The arrow
shows the last flick. Steering distance stays the same in either view.

The timed Feed keeps its own full-width glass field and central lens so
the prompts can travel toward the hit line.

Spatial maps keep a 5×5 land pocket around spawn. Hitting water fades a
Debraid plate in over the steer lock and resets the chart. Claim flashes
the wash and consumes the seal. The feed retains the braided lens.

Map Overlay and Map Focus are in-game Settings toggles, both on by default.
Turning off Overlay keeps the map in the corner. Turning off Focus skips the
edge blur and keeps the HUD up. Releasing RB restores the HUD and fades out
the blur. The expand edge plays the authored `change_item`
clip on the UI bus. Releasing RB is silent. The feed clock pauses when
skill-map input is inactive or gameplay is suspended. Changing the equipped map
starts a fresh feed on the next RB hold.

Timing and sequence definitions live in `src/feed.rs`; presentation lives in
`src/feed_view.rs`. Rhythm maps draw only the chevrons and the hit line — no
lane slots — at [`TANZ_CALLOUT_ICON_PX`], with the four lanes occupying a
third of the original overlay width.

Baseline GPU stills of the original held overlay (idle, fire flash, mid-unravel, mid re-plait)
for each authored skill map, including the DDR-style Rockadder Feed, live in
[`captures/`](captures/). They are 1920×1080 window screenshots of the real
compositor with a 3D world behind the hole. The lens radius is the spawn-clearing
pocket times `LENS_POCKET_SCALE` (0.75): about 32.9% of the short overlay axis
(~355px at 1080p).

Generate current chart and Feed captures with
`OVERLAY_LENS_CAPTURE_DIR=/tmp/dials cargo run -p maybraid-skill-map --example overlay_lens_capture`.

Run the focused checks with

```sh
cargo test -p maybraid-skill-map --lib --release --locked
cargo test -p character-items --lib --release --locked
```
