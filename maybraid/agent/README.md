# Agent drive / observe

Text commands and events so a slow-inference agent (or a Tracy flight) can
drive Discovery without frame-by-frame steering.

The crate is Bevy-free. Parse, script load, and clock playback live here.
The world plugin (only when `--agent-script` / `--agent-pipe` is set) copies
each [`PadIntent`](src/pad.rs) onto the virtual pad after HID produce, so
injected input uses the same `VirtualPad` → `CharacterIntent` path as a
gamepad or keyboard.

## Opt-in

```bash
maybraid --start-at=0,0 \
  --agent-script maybraid/agent/scripts/origin-walk.jsonl \
  --agent-events /tmp/maybraid-events.jsonl \
  --agent-quit
```

`--agent-pipe PATH` (`-` = stdin) appends live JSON lines behind the script.
`MAYBRAID_AGENT_SCRIPT`, `MAYBRAID_AGENT_EVENTS`, `MAYBRAID_AGENT_PIPE`, and
`MAYBRAID_AGENT_QUIT` are the env equivalents. With none of those set the
plugin is not added.

For reproducible captures, add `--agent-exclusive` or set
`MAYBRAID_AGENT_EXCLUSIVE=1`:

```bash
MAYBRAID_AGENT_EXCLUSIVE=1 maybraid \
  --agent-script maybraid/agent/scripts/origin-walk.jsonl \
  --agent-events /tmp/maybraid-events.jsonl --agent-quit
```

Exclusive mode uses only scripted pad input on the primary controller, ignoring
its keyboard, mouse and gamepad contributions. It holds a neutral exclusive
overlay while waiting for readiness and between commands. Device assignments
and other controllers remain active. Startup logs `agent input exclusive=true`
so a capture can verify the setting. Without this option, scripted input still
adds to physical input. The exclusive flag alone does not enable the agent;
a script or pipe is required.

Playback starts when Discovery surface is ready, when the Home / Characters
shell has been up for two seconds (terrain streaming off), or when the 90 s
ready timeout fires. A leaked `WorldGameplayEnabled` default must not block
Home-first scripts. A leading `start` / `--start-at` still boots Discovery and
skips the first-life picker. Home-first scripts (leave + pick another
character) must omit both so the shell stays on Home. Use
`MAYBRAID_NO_START_AT=1` with [`profiling/tracy-flight.sh`](../../profiling/tracy-flight.sh)
so the flight wrapper does not latch `PlayerSpawnXz`.

`{"cmd":"console","line":"player down"}` is handled only by the agent plugin
(a lethal self-`Hit`). It is **not** a Playground `/` command and is not
registered in the game shell. Death-picker scripts use it so production
builds stay free of a kill console.

For a Tracy capture on a real GPU, use [`profiling/tracy-flight.sh`](../../profiling/tracy-flight.sh)
(`MAYBRAID_VSYNC=off`, `tracy-capture` only). See [`profiling/README.md`](../../profiling/README.md).
Capture output is gitignored; publish results as a GitHub Gist linked from the PR, not in-repo.

## Commands

Line-delimited JSON. `#` and `//` comments are skipped. Internally tagged
with `"cmd"`.

| `cmd` | Fields | Clock |
|---|---|---|
| `start` | `xz` | spawn point when leading; otherwise like `teleport` |
| `hold` | `move`, `look` (`[x,y]`, gamepad-style −1..1), `focus`, `fire`, `buttons`, `secs` | holds for `secs` |
| `press` | `button` and/or `buttons` | one frame; `buttons` is a same-frame chord |
| `wait` | `secs` | idle |
| `wait_for` | `screen`, `modal`, `flow`, `pause`, `focus_row`, `focus_label`, `cycle_category`, `weapon`, `skill_map`, `lubikan`, `timeout` (default 10) | idle until the snapshot matches; fails with `detail` on timeout |
| `expect` | same matcher as `wait_for` | instant; `failed` on mismatch |
| `mash` | `buttons`, `rate_hz` (default 15), `secs`, `seed` | seeded random presses and chords |
| `goto` | `xz`, `timeout` (default 30), `radius` (default 3), `sprint`, optional `look` | steer until reached; stall jumps / strafes then fails `stuck`; pending spawn/teleport support waits with neutral input |
| `teleport` | `xz`, optional `y` | instant (utility) |
| `console` | `line` (`stats vsync`, `sky noon`, …) | instant |
| `visual_style` | `style` (`native`, `sharp`, `impressionist`, `watercolor`, `retro`, `antediluvian`, `pre_post_modern`) | instant; `started` is receipt, `finished` includes resolved `WIDTHxHEIGHT` |
| `tanz_mode` | `mode` (`tanzer`, `standard`, `toggle`) | instant; sets Tanzer without the LB+RB chord |
| `tanz` | `id` (`healing_salute`, `left_strafe`, `right_strafe`, `forward_dash`) | instant; enters Tanzer if needed and submits the Tanz |
| `screenshot` | `path` | instant start; `finished` after GPU readback writes the PNG (`detail` has mean luma) |
| `scenario` | `name`, `mark` (`start` / `end`) | instant; Tracy message |
| `quit` | | request process exit |

`goto.timeout` bounds movement time and also supplies a separate cumulative budget
for waiting on spawn or teleport support. While support is pending, movement and
stall timers pause and input stays neutral. The support budget survives readiness
changes; exhausting it fails with `support timeout`. `start` and `teleport` consume
their playback tick so a following `goto` sees the relocated player on the next tick.

Buttons: `jump` (`a`, `confirm`), `sprint` (`l3`), `stance` (`b`, `back`),
`interact` (`x`), `swap` (`y`), `ads` (`lb`), `fire` (`rt`), `focus` (`lt`),
`menu` (`start`), `map` (`select` / `view`), `swap_pov` (`r3`), d-pad.

A script with no leading `start` and no `--start-at` boots to Home. Ready
emits `detail: "menu"` once the first menu screen is up. World scripts still
wait for surface + gameplay (`detail: "surface"`).

Menu playtest scripts live in [`scripts/menu-*.jsonl`](scripts/) and are
regression tests, not Traces assets. Inventory-cycle scripts
([`scripts/inventory-cycle-*.jsonl`](scripts/)) use the same runner and the
same `wait_for` / `expect` / `invariant` path, plus `cycle` / `equipped`
events. Run them with [`bin/menu-playtest.sh`](../../bin/menu-playtest.sh)
so saves and logs stay in a temp dir. See
[CONTRIBUTING.md → Menu playtest scripts](../../CONTRIBUTING.md#menu-playtest-scripts).

Short CI e2e smokes (`scripts/smoke-*.jsonl`) drive the **full** game on
Xvfb + lavapipe. Locally:

```bash
Xvfb :99 -screen 0 1280x720x24 -ac +extension GLX +render -noreset &
export DISPLAY=:99
export VK_ICD_FILENAMES=/usr/share/vulkan/icd.d/lvp_icd.json
export MAYBRAID_VSYNC=off
export MAYBRAID_VISUAL_STYLE=sharp
export MAYBRAID_RENDER_SCALE=0.5
cargo build -p maybraid --release
bin/script-smoke.sh smoke-menu-home
bin/script-smoke.sh smoke-origin-walk
```

The GitHub [Script Smoke](../../.github/workflows/script-smoke.yml) workflow
builds the release binary once and runs five smokes in parallel. They check
waypoint arrival, the death picker, Home, pause navigation and the actor host
count. The origin walk uses the default foliage and shadows. The longer
world and map runs disable shadows and skip foliage camera draws on lavapipe.
Forest generation, selection, collision, wood and grass remain active. To
reproduce those three cases locally, use the environment above and run

```bash
for script in smoke-pause-menu smoke-mobs-guard smoke-player-down; do
    MAYBRAID_SHADOWS=off MAYBRAID_SKIP_CAMERA_DRAWS=foliage bin/script-smoke.sh "$script"
done
```

Logs upload only on failure. Do not commit captures.

See [`scripts/origin-walk.jsonl`](scripts/origin-walk.jsonl),
[`scripts/origin-idle.jsonl`](scripts/origin-idle.jsonl),
[`scripts/biome-traverse.jsonl`](scripts/biome-traverse.jsonl),
[`scripts/locomotion-mix.jsonl`](scripts/locomotion-mix.jsonl),
[`scripts/crowd-16.jsonl`](scripts/crowd-16.jsonl),
[`scripts/remote-start.jsonl`](scripts/remote-start.jsonl),
and the spawn-height scripts (`origin-first-spawn`, `origin-picker`,
`dusk-spawn`, `death-picker`, `character-switch-spawn`, `poi-picker-cycle`,
`mob-spawns`).

Profile scripts mark a `*-warmup` scenario (stream-in / first steps) and then
the measure window. `goto.look` holds the look stick while steering so a
traversal can sweep the camera without a separate `hold`.

Do **not** send `stats vsync` when the process already has `MAYBRAID_VSYNC=off`:
that command *toggles*, so it turns vsync back on and locks the Frame plot.

## Start location

A script picks where it starts with a `start` command before its first
duration command (`hold` / `press` / `wait` / `goto`):

```json
{"cmd":"start","xz":[-1500,-600]}
```

That replaces `--start-at` (and `MAYBRAID_START_AT`), so the player spawns
there and terrain streams in there — no origin load followed by a teleport.
The game logs `script start X,Z replaces --start-at`. A `start` after the
first duration command, or one sent over `--agent-pipe`, behaves like
`teleport`. Without a `start`, the script runs from `--start-at` when that
flag is set (the flight scripts pass `0,0`). Omit both: the executable boots
Home, the agent becomes ready on the first menu screen (`ready` detail
`menu`), and scripts can drive Discovery — needed to reproduce leave + pick
another character. See [`scripts/remote-start.jsonl`](scripts/remote-start.jsonl),
[`scripts/character-switch-spawn.jsonl`](scripts/character-switch-spawn.jsonl),
and [`scripts/menu-create-back-mid-spin.jsonl`](scripts/menu-create-back-mid-spin.jsonl).

## Script API version

[`SCRIPT_API_VERSION`](src/command.rs) is logged when a script loads. Bump
it when a command is added or changes meaning, and add a row here. Scripts
published outside the repo (Traces releases) state the version they target.

| Version | Change |
|---|---|
| 1 | `hold`, `press`, `wait`, `goto` (+ `look`), `teleport`, `console`, `scenario`, `quit` |
| 2 | `start` — script-chosen spawn point |
| 3 | `visual_style` — set presentation mode (`impressionist`, `sharp`, `retro`, `antediluvian`, `pre_post_modern`) |
| 4 | `visual_style` also accepts `watercolor` (720p painterly wash) |
| 5 | `visual_style` adds `native` (direct window). `sharp` is now untreated 1080p offscreen (height-fit); v4 `sharp` was today's Native |
| 6 | Menu playtests: Home boot ready (`detail: "menu"`), `confirm` / `back` / `start` aliases, `press.buttons` chords, `wait_for` / `expect` / `mash` (including `focus_row` / `focus_label`), and `screen` / `modal` / `focus` / `flow` / `invariant` events |
| 7 | Inventory cycling: `wait_for` / `expect` also match `cycle_category` / `weapon` / `skill_map` / `lubikan`; `cycle` and `equipped` events; per-frame cycling invariants (Y vs category, D-pad vs item, queue membership). Also `tanz_mode`, `tanz`, and `screenshot` (GPU readback of the presented 3D surface); Tanz mode / active Tanz emit `kind: tanz` events |
| 8 | Opt-in gameplay diagnostics: `--agent-diagnostics`, player vitals, accepted damage/death/actual-shot events, and agent-only `diagnostics on`, `off`, and `health AMOUNT` console utilities |
| 9 | Agent-only `diagnostics view YAW PITCH` resets the selected player's follow camera once, records `fixture_view`, and adds optional player pitch telemetry |
| 10 | One-shot `diagnostics npcs RADIUS` / `diagnostics npc DECIMAL_ENTITY_BITS` snapshots of at most eight nearby or one selected NPC, using cached support, ground, contact and weapon evidence |

## Opt-in gameplay diagnostics

Pass `--agent-diagnostics` (or `MAYBRAID_AGENT_DIAGNOSTICS=1`) together with
`--agent-script` / `--agent-pipe` to diagnose short lives and support state.
The diagnostics flag alone does not enable the agent. Ordinary gameplay does
not install the diagnostic message readers; ordinary agent runs omit vitals.

At the existing player sample cadence, the optional `player.vitals` object
records opaque entity bits as a decimal string, current/max health, velocity,
motor grounding, pending support, awaiting surface, gravity scale, and sleep.
Fallback-player grounding is `null` because that controller's marker is private.
Metadata comes from the already selected player, with no additional entity scan.

`damage_applied` records target/source identity, accepted amount, actual HP lost,
remaining health, and impact point. `died` preserves the source and entity before
session retirement. `weapon_fired` observes authoritative shot emission, including
shot age, rather than inferring fire from input; it does not prove that a projectile
was realized or hit anything. Use `damage_applied` for accepted hit evidence.
Names/positions may be absent if an entity
has already retired. These JSONL events do not emit Tracy text messages.

For an unmodified death investigation, leave the health pool unchanged. A
separate protected diagnostic run can start with the explicit fixture command:

```jsonl
{"cmd":"console","line":"diagnostics health 1000000"}
```

This sets the live motor player's current and maximum health once, emits a
`fixture_health` event with before/after values, and preserves damage, projectiles,
and threat behavior. It rejects non-finite/non-positive values and dead players;
it does not apply to a replacement life automatically. Mark such runs as modified
health fixtures when comparing behavior or timing.

`diagnostics off` / `diagnostics on` pause/resume gameplay observations within a
flag-enabled run. Paused events are discarded rather than replayed on resume.
Fixture mutations remain recorded even while observation is paused. Collect
diagnostic evidence outside benchmark windows: event serialization and flushed
disk writes have a cost. Nearby-NPC selection runs only for an explicit snapshot request, never at the
player sample cadence. No visibility probes are added.

For repeatable capture framing, `diagnostics view YAW_RADIANS PITCH_RADIANS`
sets the selected player's single follow-camera yaw/pitch once. Both angles
must be finite; yaw wraps and pitch uses the ordinary player aim clamp. The
command rejects ambiguous cameras and cameras targeting another actor. It
requires the startup diagnostics flag, records a `fixture_view` before/after
event even while observations are paused, and changes only camera angles.
The optional `player.pitch` field is emitted while diagnostics are enabled.
Recoil and ordinary input continue after the reset; this utility does not aim,
track targets, or continuously compensate recoil. Use the same explicit resets
on both sides of a capture comparison and disclose them as view fixtures.

For a visible floating or non-firing NPC, request a one-shot snapshot:

```jsonl
{"cmd":"console","line":"diagnostics npcs 30"}
{"cmd":"console","line":"diagnostics npc 4294967295"}
```

Both require the startup diagnostics flag and enabled observations. Radius must
be finite and in `(0, 100]` metres. Nearest selection includes at most eight mob
character bodies by player XZ distance with stable entity ties; ignoring Y keeps
floating actors selectable. Direct opaque decimal entity selection does not scan
NPCs. One pending request is allowed per frame, consumed once in `Last` as an
`npc_snapshot` event with its command `request_id`; a retired target produces an
error in that event. The command acknowledgement means queued, not yet sampled.

Snapshots read existing velocity/gravity, motor `Grounded`, shape-hit count and
nearest hit, cached ground normal, pending-support failure/held/search data,
engaged/player contact ages, spotting success/attempt ages, cached muzzle
trajectory visibility/age, and held-weapon trigger/launch readiness. Missing
components serialize as `null`. Cached ground normals and trajectories are not
new geometry checks or a computed firing decision; pending support does not
identify the private waiting-versus-settling phase. Snapshots do not mutate
actors, acquire targets or fabricate sightings. Take them outside benchmark
windows because request-time selection and JSONL writes have a cost.

## Events

Line-delimited JSON to `--agent-events`. Every line has `t` (game seconds)
and `frame`.

| `kind` | When |
|---|---|
| `ready` | world surface + gameplay (`surface`), first menu screen (`menu`), or ready-timeout |
| `player` | periodic pose (`x,y,z`, `yaw`, `move`); optional `ground` (composed Y), `map_open`, `picker` |
| `command` | `acknowledged` / `started` / `finished` / `failed` |
| `waypoint` | `goto` reached, timed out, or stuck |
| `scenario` | script markers |
| `chunk_loads` | count of new cascade chunks this frame (cheap summary) |
| `actors` | `hosts` / `bodies` / `brains` / `pending_support` plus `min_y` / `max_y` / `ground_at_min_y` when the census, pending count, or Y band changes |
| `picker` | locked spawn picker opened or closed (`open`) |
| `presentation` | offscreen `resize` / `recreate` (`window`, `target`) — must be zero in a measure window |
| `screen` | live menu screen (`home`, `gallery`, `spin_reveal`, `character`, `in_game`, `settings`, `loading`, `none`) |
| `modal` | leave prompt (`save` / `save_failed` / `discard`), `name`, catalog overlay key, or `null` when closed |
| `focus` | focused row (`screen`, `row`, optional `label`) |
| `flow` | `GameFlow` / `WorldPause` (`flow`, `pause`) |
| `invariant` | a menu or cycling invariant broke — always a playtest failure |
| `cycle` | D-pad-selected inventory category (`weapons`, `skill_maps`, `lubikans`) |
| `equipped` | active item in a cycle category changed (`category`, optional `item`) |
| `tanz` | Tanzer mode change and/or the Tanz that just became active (`mode`, optional `id`) |
| `quit` | process is exiting |

Scenario / command / waypoint / ready also emit Tracy messages when the
binary is built with `bevy/trace_tracy`.

`pending_support` counts mob bodies held by the shared spawn support lifecycle.
Check it alongside body heights when validating spawn completion: suspended
bodies have not yet passed support and clearance checks. Older event files omit
this field and deserialize it as zero; that default is not evidence of placement.

### Explicit free-camera fixture

These additive agent-console utilities require `--agent-diagnostics` at launch, but also work after `diagnostics off`; they do not enable periodic observations. Ordinary console/gameplay camera semantics are unchanged. In the full game `mode free` disables player follow but does not guarantee a camera reset, because the legacy refocus command and shared gameplay camera use different controller types.

```
{"cmd":"console","line":"mode free"}
{"cmd":"wait","secs":1}
{"cmd":"console","line":"diagnostics camera 150 30 -350 0 -0.12"}
{"cmd":"wait","secs":1}
{"cmd":"console","line":"diagnostics camera"}
```

`diagnostics camera X Y Z YAW PITCH` sets an absolute unparented camera pose with finite metres and radians, wrapping yaw/clamping pitch consistently with `diagnostics view`. `diagnostics camera` reads the actual camera without mutation. Both require Free mode, a closed map and exactly one active `Camera3d` with shared `FollowCamera`; parented cameras and custom projections are rejected. The setter resets shared map/focus camera state so idle free-fly does not restore a map pose. It does not freeze input, rumble or future gameplay changes. `diagnostics view` remains the existing player-targeted yaw/pitch utility.

Requests emit command Started then finish once in Last, after ordinary camera updates. On success `camera_snapshot.request_id` equals the command ID and includes actual local/global translation and quaternion, shared controller angles, and perspective FOV/near/far/aspect or orthographic near/far/scale. Setter records have `applied_local=true,global_pose_pre_apply=true`: the global transform still comes from propagation before that local write. Wait and request a separate snapshot (`false,false`) to verify the propagated world pose. Failures emit the matching command Failed and no snapshot. Camera/entity IDs are process-local. There is no per-frame camera scan or new observation stream; API version and older scripts remain compatible.
