# Kin crowds in Discovery

All 26 non-fish species use adaptive Kin rendering in Discovery. Members
with a mob ID and slot share pages. Standalone characters use their own
entity key and the same meshes, skinning, grips and distance thresholds.
Players and the Bikanwarda encounter keep their own renderers.
This extends the Brenal experiment for
[#1660](https://github.com/ramate-io/maybraid/issues/1660).

## Run in Discovery

Start a normal game. Encounters stream with the world. For a repeatable check,
open the console with `/` and enter these commands separately. Use open ground
and allow time for scene fulfillment and terrain support.

```text
mobs spawn herd 1 --world --seed 4
mobs spawn guard 1 --world --seed 2
mobs inspect
```

These seeds produce four Epiphants and four guards (Braidman and Wumbus).
`--world` uses Discovery's roster and allegiances. Omitting it preserves
the older stress-test rosters, including hostility toward the player.
`mobs spawn brenal 1 --seed 8` always selects three Brenal hunters.
Counters include ambient actors. Armed counts members with resolved gun
sockets. A page holds up to 12 numbered members.

| MAYBRAID_CROWD | Rendering |
| --- | --- |
| unset or `adaptive` | Individual near the camera, packed at middle distance and reduced geometry far away. |
| `individual` | One Kin mesh entity per member with the same geometry, shader and slot data as the packed control. |
| `packed` | One Kin mesh entity per page at matching detail. |
| `legacy`, `0`, `off` | Retired settings. These resolve to adaptive Kin. |

The older `MAYBRAID_BRENAL` variable is accepted when `MAYBRAID_CROWD` is unset.
For example, use `MAYBRAID_CROWD=packed cargo run --locked --release -p maybraid --bin maybraid`.
Keep the player, location, camera, graphics settings and build profile fixed.

For a matched comparison, use **individual versus packed**. The generated
actor path no longer instantiates an older body alongside the Kin model.
In the four Discovery quarters, a district reserves four lanes in one shared
page across the visitor, civilian and guard rosters. Adaptive keeps that
page packed up close and switches to the reduced mesh at distance. The
explicit individual mode remains available for comparisons. In general,
adaptive uses the
closest active 3D camera to any member on a page. The entry and exit thresholds
are 11/15 m for individual draws and 56/48 m for reduced meshes. Visual changes
never promote or retire physics bodies.

### Population sweep

Start each row in a fresh session. The count argument is the number of hosts.
The roster totals below are checked by a test in `world/lib/src/mob_spawn.rs`.
Actual active counts depend on support, LOD, deaths, streaming and ambient packs.

| Requested members | Console command |
| ---: | --- |
| 3 | `mobs spawn brenal 1 --seed 8` |
| 12 | `mobs spawn brenal 1 --seed 10` |
| 64 | `mobs spawn brenal 10 --seed 0 --spacing 16` |
| 256 | `mobs spawn brenal 32 --seed 1 --spacing 16` |
| 1,024 | `mobs spawn brenal 135 --seed 9 --spacing 16` |
| 4,096 | `mobs spawn brenal 537 --seed 6 --spacing 16` |

Check actual members, bodies and colliders at matched population before comparing
timings. Record CPU pose, transforms, extraction, terrain queries, GPU execution,
visibility, queue writes and the cost of switching tiers. The reported visual
entity count precedes culling and batching. It cannot establish a hardware draw
count. Bytes are the per-frame slot payload submitted to ShaderBuffer. Measure
actual device traffic separately. Avoid recording screenshots during profiling.

## Spotting a pack attack

Discovery packs pursue spotted hostile targets, including herd members and the
player. Watch the hunter’s first movement to tell which strike is coming.

| Hunter | Windup | Strike | Base damage |
| --- | ---: | --- | ---: |
| Brenal | 0.30 s | Crouches, then springs forward and bites | 16 |
| Claber | 0.40 s | Rocks back onto its hind feet, then slams its crown down | 21 |
| Croconot | 0.50 s | Coils sideways and snaps its jaws in a sweep | 26 |

Brenal and Croconot open their jaws during the windup and close them at
impact. The shader turns a separate lower jaw about a hinge in the head.
Caole, Epiphant, Hars, Sonyak and Ylter have no offensive pack strike.

The build adds its damage bonus. At impact the hunter checks the original
target, sighting, direction, reach and cover again. A successful strike sends
one attributed hit through the damage system. A target can dodge the swing.

To record the three attacks against a stationary Hars, run the example below.
It stages sightings and hostility, then runs the game’s targeting, strike and
damage systems. The console reports each impact and remaining health.

```sh
mkdir -p /tmp/strikes
STRIKE_DIR=/tmp/strikes cargo run --locked -p mob-characters --example strikes
```

Set `STRIKE_DOWN=1` to start each Hars at 15 HP and record the fall.
Downed members fold and roll onto the terrain over 0.73 seconds, using
the same packed draw. In Discovery the corpse system then hides the body
for the spirit effect. The standalone example stops at the resting pose.

## Repeatable visual check

```sh
mkdir -p /tmp/brenal /tmp/kin /tmp/kin-solo
CROWD_DIR=/tmp/kin cargo run --locked -p mob-characters --example crowd
CROWD_SOLO=1 CROWD_DIR=/tmp/kin-solo cargo run --locked -p mob-characters --example crowd
BRENAL_DIR=/tmp/brenal BRENAL_FILM=1 cargo run --locked -p mob-characters --example brenal
```

The crowd example renders a portrait for every species across three mixed pages.
The solo run omits both roster components and checks that all 26 still draw independently.
The Brenal example uses the gameplay character materializer, Avian and three scripted
velocities on a ramp. It supplies the ramp normal directly and leaves AI out.
Frames 025 and 026 show a frozen pose straddling a switch from individual to
packed rendering. Compare them at the pixel level. Frame 046 applies a spatial
impulse to the middle member. The example switches back at 055, packs again at
075, then checks adaptive far and near rendering after the recorded segment.
Omit BRENAL_FILM for stills. The default run without BRENAL_DIR checks the
transitions without recording.

## Implementation boundaries

- Bake all three looks at both detail levels from the workspace root with
  `blender -b -t 2 -P maybraid/world/layers/mobs/characters/generated/bake_crowd.py`.
  Run the adjacent `bake_brenal.py` separately for the original hunter.
  The order in `CharacterSpecies::VALUES`, the bake and the shader must agree.
  Blender is only needed to regenerate the checked-in assets.
- Meshes decode on demand. Identical layouts share geometry. The shader clips
  retired lanes, and each page retains its buffer across tier changes.
  A changed page submits 960 bytes plus 384 bytes when grips are active.
  Equipped firearms retain their actual rig, sockets and barrel. Hand motion
  approximates the grips. Clothing is baked into each look while the inventory
  and loot use the gameplay bag.
- The parent entity generation identifies the incarnation. Each body retains
  one lightweight heading child for the game's hurtbox yaw. No per-joint ECS
  hierarchy is assembled. Avian alone moves and collides. Resolved travel
  advances the gait phase. The vertex shader poses the legs, neck, ears and
  tail and aligns the body to the controller's walkable support plane. The
  heading smooths abrupt support changes across slope seams and draw tiers.
- Normal health loss triggers a flinch. A separate PackImpulse message samples
  distance and falloff on CPU, rejecting old events and events from before a
  replacement. The GPU animates the response. The message never deals damage.
- This is a procedural gait with baked weights. It does not play the original
  authored clip library. The controller supplies support on both terrain and
  structures. A GPU height atlas, per-paw foot locking and independent GPU
  simulation remain outside this pass.
