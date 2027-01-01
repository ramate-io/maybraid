# Fisticuffs and individual blades

![Right hand, left hand and a mixed loadout](gallery/hands.png)

[Discovery captures](gallery/discovery.jpg) · [Single and dual wielding in motion](gallery/hands.mp4)

## Equipping tools

[Move Lantern from slot 3](gallery/tool-picker.png) · [See the pair in slot 2](gallery/tool-slots.png)

Open **Inventory → Tools**. Each numbered row is one stop in the weapon
cycle. Use up and down to move between rows and left and right to choose
a hand. Confirm a cell to open the normal item picker. Pick an owned blade
to equip it immediately, or go back to cancel that choice.

| Selection | Result |
| --- | --- |
| Empty hand and an owned blade | Wield it alone or fill the second hand. |
| Blade held in another row | Move just that copy here. Its former partner stays in place. |
| Blade already in the selected hand | Clear that hand. |
| Blade in the opposite hand | Exchange the hands, including when one is empty. |
| Firearm, charge or Fisticuffs | Use the entire row. An equipped tool exchanges rows with the destination. |

Choose a blade for a row occupied by a whole-slot tool to replace it.
Displaced items stay in the bag. Empty rows close up. The next free row
accepts a new loadout. Two matching blades require two copies.

In play, use **Y** with Tools active to cycle whole rows. Reordering moves
both hands together. Dropping a blade leaves its partner in the same hand.
Version 8 saves store the assignments in the weapon queue. Loading a
version 7 save migrates the hand and partner links. Older fixed sets become
two individual blades with equipped pairs preserved.

Hold LT in Standard mode to draw. The left stick steers the left blade and the
right stick steers the right blade. An empty hand stays tucked and cannot land
a blade strike or parry. The rim is vertical or sideways, half throw
gives 45 degrees of depth, and the center points straight ahead. Bringing a
stick home from the rim is a thrust. With LT up, RT still throws a jab.
Keyboard uses F, WASD for left, IJKL for right, and G to jab.

Point both sticks together for a short beat to step in that direction while
facing forward. Releasing LT restores ordinary movement and camera control.
The [character controller](../../controllers/character/README.md#paired-sticks)
resolves ownership before action dispatch.

## Collectible blades

One in three starter bags equips one blade in slot three. Both firearms stay
equipped and the charge stays in the bag. Armed Mercenaries, Specialists and
Mist have a one-in-four chance to carry one spare blade eligible for loot.
Their AI keeps using the primary firearm.

The original sets below are examples. Any two owned blades can be combined.

[Six new designs](gallery/paired-relics.png) · [Art comparison](gallery/comparison.png) · [Matching guards](gallery/guard.png) · [Matching sets in motion](gallery/paired-relics.mp4)

| Pair | Left | Right | Play |
| --- | --- | --- | --- |
| Tidebreakers | Bellwake · 0.95 m | Skate · 1.14 m | Broad sweeps, longest recovery |
| Red Court | Kestrel · 0.84 m | Regent · 1.19 m | Short hooks and long thrusts |
| Night Orchard | Lantern · 1.03 m | Thorn · 0.92 m | Wide guard, quick follow-up |

The bronze tide gauges, solar dials and seed cages are part of each
blade’s mesh. Suspended pieces stay fixed relative to the grip. The bright
cores use vertex colors and share the unlit material with the metalwork.

[Blade profiles](../../world/layers/mobs/characters/items/src/melee.rs)
set reach, sweep radius and recovery for each hand. Contact uses a swept
capsule approximation. The cutouts and teeth are visual details.
The inventory still and equipped model use the same generated mesh.
The HUD loads the projected masks immediately. After changing the geometry,
regenerate them from the repository root with Pillow installed.

```sh
cargo run -p fisticuffs-user --example paired -- --profiles | python3 maybraid/art/relics/profiles.py --melee
```

Capture the full rack or run the controller study with one pair.

```sh
cargo run -p fisticuffs-user --example paired -- /tmp/kin --rack
cargo run -p fisticuffs-user --example paired -- /tmp/kin --pair red-court
cargo run -p fisticuffs-user --example paired -- /tmp/right --hands - regent
cargo run -p fisticuffs-user --example paired -- /tmp/left --hands lantern -
cargo run -p fisticuffs-user --example paired -- /tmp/mixed --hands lantern skate
```

The other pair IDs are `night-orchard` and `tidebreakers`. Omit `--pair`
to capture the original set.

## Guard and footwork

The two sticks drive independent grips along wide outside arcs and shorter
inside arcs. The blade meshes and hit sweeps use those same sockets. On
Braidman, the [Kin pose solver](../../world/layers/mobs/characters/lib/src/kin/pose.rs)
turns the chest toward the cut, raises the leading shoulder and bends each
elbow toward its grip. The neck counters the turn. Neither
torso follow-through nor footwork can move a stationary blade or trigger a hit.

On level ground the [guard stance](../../world/layers/mobs/characters/lib/src/kin/footwork.rs)
blends in over 160 ms and out over 180 ms. A cut loads one bent leg. During
movement the supporting foot compensates for actual root travel while the
other foot steps toward its next plant. A stop finishes the step and brings
the trailing foot back. Reach limits can shorten a plant on fast reversals.
Jumps, crouches and special clips retain their own leg poses.

Run `cargo run -p fisticuffs-user --example paired -- /tmp/guard --steps` to
capture the scripted guard, sidestep, advance and recovery. This flat stage
uses routed move intents and the player clip driver with simulated translation.

Mouse **RMB** is analog focus / aim and **LMB** is UseItem. They share the
trigger axes but **do not** emit `AttackLeft` / `AttackRight` — starting to aim
must not throw a jab. Non-mouse trigger edges remain independent while a mouse
button is held, including after a capture ends.

Jabs require Fisticuffs or a blade loadout in the primary slot. A host opts
its bag-backed actor into `items/equipment` inventory reconciliation; equipment
queues the shared teardown/hold request, and this crate installs or immediately
cancels/removes [`FisticuffsUser`](src/lib.rs). An empty weapon queue does not
enable punches. Held guns and grenades keep LT/RT as focus/fire.

## Aim

[`PlayerLook`](../../player/lib/src/identity.rs) is camera **−Z** forward. The posed
humanoid is character space (**+Z** fight-forward, **+X = character left**).
**Look left** is camera **+yaw** (player view). Camera-to-character is a
**180° yaw** (negate X and Z). [`JabAim`](src/aim.rs) converts look into that
frame, clamps to a punching cone, and quantizes:

| Axis | Clamp | Step | Buckets |
|---|---|---|---|
| Pitch | −24° (belly) … +36° (above head) | 12° | −24, −12, 0, +12, +24, +36 |
| Yaw | ±24° off body facing | 12° | −24, −12, 0, +12, +24 |

Level look maps to `DEFAULT_JAB_TARGET`. The same quantized character-space
point is written to `JabParams.target` and [`FisticuffsStrike::target`].

Aim is **latched when the jab starts** (`just_started`), not at Active. Chamber
already points at the cone; look changes mid-punch do not retarget.

`ArmAim` is character-space and **not** resolver-mirrored. The punching arm
lerps onto the look direction as it extends, so shoulder→tip tracks the
quantized angle at Active. Level jabs sit outboard of the midline (`left.x > 0`,
`right.x < 0`). A full opposite-side yaw is a cross-body shot.

## Timing

The authored [`Jab`](../../world/layers/mobs/characters/animations/src/animations/jab.rs)
clip is one-shot at [`JAB_DURATION_SECS`](../../world/layers/mobs/characters/motion/src/clip.rs)
(`0.42 s`). Clip envelopes are unchanged; gameplay startup ends during the
authored snap so Active sits on the incoming fist:

| Phase | Clip progress | Seconds | What |
|---|---|---|---|
| **Startup** | `0.00 .. 0.32` (`JAB_STARTUP_END`) | 0.134 s | Chamber then incoming snap |
| **Active** | `0.32 .. 0.52` (`HOLD_END`) | 0.084 s | Hit window through full-extension hold |
| **Recovery** | `0.52 .. 1.00` | 0.202 s | Return to guard |

A press during startup or active **queues one** follow-up (latest wins). A press
during recovery **cancels into** the next jab immediately. That queue/cancel
slot is the combo-graph hook. A tick that would skip the entire active window
stops at its entry for one observable frame, allowing one strike and hit sensor
before recovery continues on the next tick.

## Gameplay / visuals

`AttackState` owns time, side, and the latched [`JabAim`](src/aim.rs). During
the active window the crate emits [`FisticuffsStrike`](src/lib.rs)
(`attacker`, `side`, `kind`, `combo_step`, clip `progress`, quantized `target`)
and spawns a short-lived fist / forearm [pose marker](src/sensor.rs) from the
character and aim. The marker carries no Avian collider. A swept capsule runs
from the chamber area to the intended fist endpoint, querying Fixed and
Animated solids. Its first contact emits [`FisticuffsImpact`](src/lib.rs) with
the struck collider and world surface point/normal. A jab can land once; a
solid without Health still stops damage reaching anything behind it. A Health
owner receives
`damage::Hit { source: Some(attacker), allow_self: false, amount: PLACEHOLDER_JAB_DAMAGE }`.
[`HitCapsule`](../../player/lib/src/hit.rs) stays receive-only.
[`maybraid-audio`](../../audio/) plays the same authored damage flinch grunt
the hurt character already uses (`FlinchSounds::play`, `Voices` bus) and plays
a spatial landing thump from the impact event on the `Impacts` bus.

The sensor exists **only** while [`AttackPhase::Active`](src/attack.rs). Cancel,
weapon swap (`FisticuffsUser` removed), death / `Downed`, and routing capture,
disconnect, or reassignment tear it down. Source suspension freezes the assigned
actor’s clock and hit resolution; other actors continue. Resume continues the
same attack, retaining its consumed-contact latch. Impacts and damage are once
per strike. There is
no combo-step damage scale — `combo_step` is reserved for a later combo graph.

`PLACEHOLDER_JAB_DAMAGE` (12) and the capsule radius / length / reach are
**not final balance**. `FisticuffsSensorDebug(true)` draws the live volume
(world playground chrome turns it on). Player-sourced `DamageApplied` already
raises combat-hud `+1` / `+2` / `+5` hit markers.

The visual layer writes `AnimClip::Jab` + `AnimProgress` on the body mailbox
**after** locomotion and **before** anim apply. It does not touch the capsule
motor, `MoveWish`, or hit volumes. Locomotion physics keep working; the walk
cycle is replaced for the punch because `Jab` is a **full-body** clip (lead-leg
stance, trunk, both arms). A later combo graph can switch to an upper-body mask
if gait should continue.

Mailbox already crossfades on `AnimId` change (walk ↔ jab) from the visible
pose. Same-`AnimId` restarts (left ↔ right, or recovery cancel) call
`AnimMailbox::restart_from_visible`, the runtime equivalent of
`Transition::from_visible`.

## Play

In the world / game, equip **Fisticuffs** from Inventory → Tools (it is an
intrinsic, non-droppable bag item), then tap LT/RT (or F/G). Default starter
loadouts queue firearms and a grenade first; Fisticuffs stays in the bag until
selected. Look aims the jab; RMB aims the camera without punching. Switching
to a gun or grenade cancels a chambered punch before it can fire.

The authored clip can still be scrubbed in `characters-playground`:

```bash
cargo run -p characters-playground -- character assemble --animation jab --side left
cargo run -p characters-playground -- character playback --progress 0.47
```

Headless jab-hit stills (sensor volume + combat-hud marker on a dummy):

```bash
FISTICUFFS_JAB_CAPTURE_DIR=/tmp/fisticuffs-jab \
  VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json \
  WGPU_BACKEND=vk \
  xvfb-run -a cargo run -p menu-playground --example fisticuffs_jab_hit_capture
```

## Runtime and presentation

`register_fisticuffs_user_runtime` installs the attack machine, equipment
hold/teardown, strike and impact messages, and hit resolution once. Headless gameplay uses
this same runtime without audio or mesh assets. Hit resolution runs when the host
has physics; attack timing and sensor lifetime still run without it.

`FisticuffsUserPlugin` adds clip presentation, debug drawing, and strike vocals
on top of that runtime. Installing it after gameplay does not register a second
attack machine.

Jab input consumes addressed `ActorIntentEvent` values. Pending requests retain
`Routed` provenance and are validated immediately before starting after the
attack tick, so retired input cannot start a punch and chamber-time aim remains
observable. `ActorRoutingEvent` cancellation applies only to the actor that lost
delivery. Per-actor `ActorControlStatus` freezes attack time and damage during
suspension; autonomous actors continue independently.

## Paired contact rules

* Drawing, walking and holding a guard do no damage. Each hand must travel
  14 cm at the tip and reach 2.6 m/s to strike. Settle it between strokes.
* The sweep tests the nearest solid along successive blade directions. A
  solid contact consumes the stroke. Recovery is 200 ms. Moving an opposing
  blade into the path at over 3.5 m/s extends the attacker's recovery to 420 ms.
* The volume is a straight padded segment for each relic. The two tips of
  Tideglass and the curve of Ochre Moon are visual details. Interception
  currently applies between paired relics only. It does not modify incoming
  projectiles, jabs or area attacks.
* Physical contacts use the ordinary damage, hurtbox and impact sound paths.
  The grip sample and stroke history are owned by the equipped actor.
  Rebinding and interrupted delivery reset the stroke history.

For a repeatable front view, run
`cargo run --locked -p fisticuffs-user --example paired -- /tmp/paired-frames`
from the workspace root. The example produces 96 frames at 24 fps using
scripted virtual pads and the modular Kin body. It exercises the pose and
rendering path only. The routed thrust test in [lifetime.rs](src/lifetime.rs)
uses the physics runtime and a target collider.
