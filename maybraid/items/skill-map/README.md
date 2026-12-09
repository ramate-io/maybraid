# Skill maps

Skill-map items share one inventory slot and the existing Laufer / Tanz inputs.
Their category chooses either a spatial map or a timed feed. The original
Fireball, Dumbwave, Rockadder, and Cosimo maps keep their spatial behavior.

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

Holding RB expands the map from the bottom-right corner into a full-screen
stained-glass overlay. The glass outside the lens has the same 84% backing
across all maps, with a small opacity lift along the leadwork. Map pigments
still color the glass, and solid power tiles, water, and Feed arrows retain
their contrast. Spatial maps keep a 5×5 land pocket around spawn so the origin
2×2 is never water. Hitting water fades a black Debraid plate in over the
steer lock. Lowering `style.w` increases land alpha in the map render target
before compositing. Map Overlay and Map Focus are in-game Settings toggles
(on by default). Overlay
off keeps the map in the corner. Focus off skips tunnel vision and HUD hide.
While focus is on and the overlay is up, the rest of the HUD hides and a
vignette-style edge blur (`TUNNEL_VISION_STRENGTH` / `TUNNEL_VISION_RADIUS` /
`TUNNEL_VISION_DARKEN`) fades in on the 3D camera so the centre stays sharp
enough to navigate. The stained-glass field leaves a circular lens centred
on the spawn-clearing pocket and scaled by `LENS_POCKET_SCALE`. Three
over-under strands carry moving violet, amber, and mint highlights.
Small wisps follow the outside of the weave, leaving the live world and
outlined Feed marks clear in the centre.

Claim sends a gold sheen across the glass and brightens the braid. Debraid
unravels the strands from the top and tapers the loose bends. The dark rim fades
with the uncurl and returns as the strands re-plait. Releasing RB restores the
HUD and fades out the blur. The expand edge plays the authored `change_item`
clip on the UI bus. Releasing RB is silent. The feed clock pauses when
skill-map input is inactive or gameplay is suspended. Changing the equipped map
starts a fresh feed on the next RB hold.

Timing and sequence definitions live in `src/feed.rs`; presentation lives in
`src/feed_view.rs`. Rhythm maps draw only the chevrons and the hit line — no
lane slots — at [`TANZ_CALLOUT_ICON_PX`], with the four lanes occupying a
third of the original overlay width.

GPU stills of the held overlay (idle, fire flash, mid-unravel, mid re-plait)
for each authored skill map, including the DDR-style Rockadder Feed, live in
[`captures/`](captures/). They are 1920×1080 window screenshots of the real
compositor with a 3D world behind the hole. The lens radius is the spawn-clearing
pocket times `LENS_POCKET_SCALE` (0.75): about 32.9% of the short overlay axis
(~355px at 1080p).

Run the focused checks with:

```sh
cargo test -p maybraid-skill-map --lib --release --locked
cargo test -p character-items --lib --release --locked
```
