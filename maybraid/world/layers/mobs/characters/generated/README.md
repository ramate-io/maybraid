# Brenal crowd pilot

This is the visual prototype for [#1660](https://github.com/ramate-io/maybraid/issues/1660).
The game defaults to the existing character path. Set the environment variable
before startup. Only Brenal pack hunters with an ordinary mob ID and a numbered
slot participate. Other species, herds, guards and player characters keep their
usual presentation.

## Run in Discovery

From the workspace root, use a machine with the game's normal graphics and
build dependencies. Pick the same character, location, camera, graphics settings
and build profile for each run.

```sh
MAYBRAID_BRENAL=packed cargo run --locked --release -p maybraid --bin maybraid
```

Once in Discovery, open the console with `/`. Enter `mobs spawn brenal 1 --seed 8`
for a three-member pack. The command constrains the species pool of a normal
`Pack`. It preserves the host AI, build distribution, empty inventory, spawn
clearance, support checks, high-detail roster lifecycle and replacement logic.
Use `mobs inspect` after streaming settles. Counts include ambient mobs and
the packed counters describe all active Brenal packs in the world.

| MAYBRAID_BRENAL | Rendering |
| --- | --- |
| unset | Original character assembly, animation mailbox and rig. Use this to profile the existing workload first. |
| `individual` | One Kin mesh entity per animal with the same geometry, shader and slot data as the packed control. |
| `packed` | One Kin mesh entity per pack at matching detail. |
| `adaptive` | Individual near the camera, packed at middle distance and reduced geometry far away. |

The matched comparison is **individual versus packed**. The original renderer
uses different art and pose work. Report it separately. Adaptive uses the
closest active 3D camera to any member in a pack. The entry and exit thresholds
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

## Repeatable visual check

```sh
mkdir -p /tmp/brenal
BRENAL_DIR=/tmp/brenal BRENAL_FILM=1 cargo run --locked -p mob-characters --example brenal
```

The example uses the gameplay character materializer, Avian and three scripted
velocities on a ramp. It supplies the ramp normal directly and leaves AI out.
Frames 025 and 026 show a frozen pose straddling a switch from individual to
packed rendering. Compare them at the pixel level. Frame 046 applies a spatial
impulse to the middle member. The example switches back at 055, packs again at
075, then checks adaptive far and near rendering after the recorded segment.
Omit BRENAL_FILM for stills. The default run without BRENAL_DIR checks the
transitions without recording.

## Implementation boundaries

- The three Blender Kin models are decimated and weighted offline. To regenerate
  the embedded meshes, run `blender -b -t 2 -P maybraid/world/layers/mobs/characters/generated/bake_brenal.py`
  from the workspace root. No Blender installation is required to play.
- A shared indexed mesh template holds 3, 6, 9 or 12 lanes. The vertex shader
  clips empty lanes. Each pack retains a fixed-size 960-byte storage buffer
  across changes of visual tier. The renderer uploads a whole changed page.
  This prototype uses ordinary Bevy visibility and draw submission.
- The parent entity generation identifies the incarnation. Each body retains
  one lightweight heading child for the game's hurtbox yaw. No per-joint ECS
  hierarchy is assembled. Avian alone moves and collides. Resolved travel
  advances the gait phase. The vertex shader poses the legs, neck, ears and
  tail and aligns the body to the controller's walkable support plane.
- Normal health loss triggers a flinch. A separate PackImpulse message samples
  distance and falloff on CPU, rejecting old events and events from before a
  replacement. The GPU animates the response. The message never deals damage.
- This is a procedural gait with baked weights. It does not play the original
  authored clip library. The controller supplies support on both terrain and
  structures. A GPU height atlas, per-paw foot locking, independent GPU
  simulation and new hunting attacks remain outside this pass.
