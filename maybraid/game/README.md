# Maybraid Game

The actual Maybraid game.

Starts on the home screen ([`HomeMenuChoice`](../menu/screens/src/home.rs)):

| Row | Behavior |
| --- | --- |
| **Discovery** | Opens spawn selection in Discovery. Appears first once you have a saved character. |
| **Characters** | Opens the gallery. This is the first choice on an empty roster. |
| **Settings** | Opens the shared in-game settings overlay (shadows, visual style and gameplay waypoints). **Back** / **Escape** / **B** returns to the home screen. |

The mosaic uses the six rays of the Maybraid Sun. Rebuild the menu texture with
`node maybraid/art/menu/sun.mjs` from the repository root with Inkscape on PATH.

In world, **Start** (**Enter** on keyboard) toggles the in-game pause menu.
**Start** again resumes play. **Leave** on that menu returns home. **Settings**
there opens the same overlay; **Back** dismisses back to the pause menu (or the
character screen when opened from pause).

Open **Settings → Waypoints** to turn on **Mobs** for the current session or
pick individual objectives under **Active Quests**. Tracked quests show the
same marker at the known site when the target streams out, and follow the live
target when it returns. The selected character's quest progress and tracking
choices are saved.

During the rollout, Bikanwarda is available in Active Quests for every selected
character until they complete it. New quest entries start with HUD tracking
off. Discovery streams the encounter at the rollout site or a previously saved
site. Freeing or killing Bikanwarda completes the quest and clears the marker.
The temporary grant is tracked in [#1667](https://github.com/ramate-io/maybraid/issues/1667).

```bash
cargo run -p maybraid
```

### Create a Kin Braidman

Run `cargo run --locked -p maybraid`. From Home, open
**Characters**. Choose **Create** with the mouse, **N** on the keyboard or
**Start** on the controller. The game rolls a starter kit and shows what you received.
Continue with Braidman selected. The initial preview uses the rolled
clothes and weapon. **Inventory** only lets you manage the items you
already have. Changing the face preset leaves the roll alone. Choose a starting preset, then change **Face**, **Hair**, **Cape** or
**Clasp**. Drag in the preview area with the pickers closed to rotate the model.

In **Build**, drag **Chest**, **Belly** and **Head size** or use the step
buttons. Each slider has 101 positions. The fitted mesh changes before
skinning, leaving movement, reach and collision alone. Older size names
load at the equivalent stops.

After saving, open **Edit** in the gallery. Use **Dress** to change **Top** and **Bottom** independently. **Worn**
follows the corresponding inventory category. **Base** uses the original
Kin layer. Vesper, Thorn, Barley and Kestrel override that layer visually.
The hood covers hair. Cape and clasp are features of the base top.

In the saved editor, use **Armory** to cycle the equipped queue with **Primary** when multiple
weapons are equipped. **Design** changes the current firearm between
Original, Sandpiper, Tern and Redstart without changing its stats. Add or
remove weapons in **Inventory**. The Kin preview follows the selected gun.

**Colors** replaces the editor controls with eight dye rows. Choose **Done** to return. The pale ring marks the current dye and the
outer gold ring follows focus. Use **Outfit** to apply Ember, Reed, Dusk,
Orchard or Glacier to clothing while keeping the face, hairstyle, skin and
hair color. You can still change individual swatches afterward. Changing
**Preset** resets the entire recipe. **Classic** returns to the original editor.

Save and return to Home. Choose **Discovery** with that character active.
Use the character gallery to reopen a saved Kin, change the look or kit and
save or discard changes. Species stays locked. Existing Classic characters
retain their original appearance rules.

Discovery uses the painted Kin cast for all 26 terrestrial mob species,
including actors without a roster slot. See the [crowd guide](../world/layers/mobs/characters/generated/README.md)
for comparison modes and the [Kin atlas](../art/characters/ford/wash/kin/atlas/README.md)
for player fits, outfit captures and source assets.

Headless / Tracy flights can inject pad input from a script (same
`VirtualPad` path as a gamepad). See [`maybraid/agent/README.md`](../agent/README.md).

```bash
MAYBRAID_VSYNC=off cargo run -p maybraid -- \
  --start-at=0,0 \
  --agent-script maybraid/agent/scripts/origin-walk.jsonl \
  --agent-events /tmp/maybraid-events.jsonl \
  --agent-quit
```

Assets live in this crate’s `assets/` symlink (`maybraid/assets`). A packaged
`.app` reads `Contents/Resources/assets` instead; see [packaging/](../../packaging/).

```bash
packaging/scripts/package-macos.sh
open dist/Maybraid.app
```

## Error recovery

The executable has two boundaries. Neither replaces fixing the bug.

### ECS errors (in-process)

Bevy 0.19 routes failed commands, `Result` systems, observers, run conditions, and system-parameter validation through one fallback handler. Errors at `Severity::Error` or `Severity::Panic` (the default when a site does not set a severity) are logged, appended to `errors.log` next to `panic.log`, and recovered:

| State when the error happened | Destination |
|---|---|
| `GameFlow::World` | The active game: menus and pending show requests are cleared (`MenuScreens::clear`), any character editor session ends (`end_character_editor`), open menu modals drop (`MenuModalStack::clear`), and `WorldPause::Playing` is set |
| `GameFlow::Home` / `GameFlow::Characters` | Home (same-state `set` re-runs `OnExit` / `OnEnter` in 0.19) |
| `GameFlow::LoadingWorld` | Home, after the loading shell tears down |

A short toast names the log file. More than three recoveries in ten seconds, or an error while a recovery is already applying, escalates from the world to Home and then exits (code `2`) if Home keeps failing. The in-progress flag clears once that step's commands have flushed and recovery did not itself enqueue another error, so a later isolated command error recovers at the same level again. Render-world errors are logged and count toward that guard but do not change game state on their own.

`MAYBRAID_STRICT_ERRORS=1` keeps today's panic-on-ECS-error behavior. Development builds and `--agent-*` runs default to strict. Release builds default to recover. A playtest that opts out of strict still treats any recovery as a failure (the process exits `2`).

Sites that expect a miss should keep using `try_*` or `.with_severity(Severity::Warning)` so they do not enter recovery.

### Panics (relaunch)

An `unwrap`, `expect`, out-of-bounds index, or `panic!` still leaves `App::update`. The panic hook writes `panic.log` (see [`panic_log.rs`](src/panic_log.rs)). Release builds then run a supervisor in the same binary: the parent has no window, the child is the game, and an abnormal exit (non-zero, signal, or a `panic.log` newer than the child start) relaunches with `--recover` (Home, or Discovery when `last_session` and the active character are valid). At most three relaunches in two minutes; then the parent stops and prints the log path.

`--agent-*` runs never relaunch, so playtests see the real exit code. `--no-supervise` skips the parent. `MAYBRAID_SUPERVISE=1` forces a supervisor in debug builds; `MAYBRAID_SUPERVISED=1` marks the child.

The supervisor lives in the game binary, not the packaging scripts. A macOS `.app` therefore shows two processes while the game is up (parent + child). Clean window / Cmd+Q exit is `0` and must not relaunch.

### Reading the logs

`MAYBRAID_LOGS` overrides the directory. Otherwise:

- macOS: `~/Library/Logs/Maybraid`
- Windows: `%APPDATA%/Maybraid/logs`
- Linux: `$XDG_STATE_HOME/maybraid/logs` or `~/.local/state/maybraid/logs`

`panic.log` is a Rust panic (process died). `errors.log` is a recovered ECS error (process stayed up).
