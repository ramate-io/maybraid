# World opaque rendering

The #1737 M4 Pro comparison at Area 1746 reduced opaque vertex time from
3.13 to 1.90 ms while fragment time held at 16.27 vs 16.21 ms. That is a
whole-pass measurement. This experiment separates the cost of starting the
pass, drawing the scene, evaluating surfaces and shading hidden layers.

## Short native check

Use one release binary, retained GPU vegetation, default clusters,
`MAYBRAID_FOLIAGE_PATH=depth`, fullscreen 1920 × 1080, Sharp, Low proxy
shadows and VSync off. Restart per configuration. Match the Area 1746
forest camera, sun, grass, tree inventory and streaming state. Reject a
missing layer or changed viewpoint from the quality comparisons.

1. With no draw skips, compare the default against `MAYBRAID_WORLD_RENDER=local-depth`.
   Confirm **tree depth encoded in camera prepass**. Inspect the ground,
   canopy rim and a slow turn for holes, grass parting and edge ink. Compare
   **total** GPU busy, depth prepass, opaque vertex and fragment, shadow
   time and presentation. Charging the cutout to a different pass can
   improve the opaque number while losing time overall.
2. Take short stationary samples with `flat`, `prepass-only` and `empty`.
   These three deliberately change the image. If flat is close to full
   shading, prioritize coverage, depth and bandwidth. If it is much faster,
   try `unlit`, then vary the largest likely contributor below. Repeat
   the useful pair in an open or built-up view before generalizing.
3. If the residual is large even with empty lists, compare Sharp against
   `MAYBRAID_VISUAL_STYLE=native` at the same actual target resolution.
   Unset `MAYBRAID_FORCE_OFFSCREEN` and check target format, sky, attachment
   stores and the separate presentation pass in Metal.
4. Only take a matched walking pair for a visually acceptable win. Score
   frame p95/p99, missed frames, Main App, drawable wait and memory. Keep
   screenshots outside the timed interval. Log compilation hitches separately.

Use `MAYBRAID_GRASS_AUDIT=draw` for untimed cold launches to read selection,
overflow, indirect instance counts and recent encoded calls on the production
shader. A zero indirect count points upstream of rasterization. Nonzero
instances with missing grass warrant inspecting draw calls, bounds, depth
and blade positions. The first sample has no prior calls. The original
`=1` mode additionally counts live/generated sites using shader atomics.
Disable all audits for timing.

## Controls

`MAYBRAID_WORLD_RENDER` accepts comma-separated switches at startup.
Choose at most one of the first five. Compare one change per run.
Effects interact and differences cannot be summed.

| Switch | What changes |
| --- | --- |
| `empty` | Temporarily empty the camera opaque and alpha-mask lists in both the forward prepass and main pass. Keep attachments, clears, sky, preparation, shadows, transparent draws and presentation. |
| `prepass-only` | Empty those main-pass lists while retaining regular prepass draws. |
| `flat` | Keep depth and cutouts. Return flat color or interpolated pigment before surface detail and lighting. |
| `unlit` | Return material color after detail, before lighting, fog, ink and material tone mapping. |
| `painted` | Replace mesh PBR with hemisphere and directional paint lighting. Retains cascade visibility and exposure. Excludes local lights, environment reflections and specular response. |
| `tree-depth` | Prefer the camera depth prepass for tree coverage. This is the default for eligible cameras. Incompatible with empty-list tests. |
| `local-depth` | Keep foliage coverage immediately before the color draw. Do not add wood to the prepass. |
| `reference` | Restore previous fog, edge and coverage calculations with local depth. Add `tree-depth` to isolate the draw order change within this control. |
| `fog-off` | Disable ground and descriptor tree fog. |
| `receive-off` | Skip surface shadow reception and ground shade estimation. Bevy's terrain fog has independent shadow lookups. Pair with `fog-off` on both sides to isolate all receiver work. |
| `pom-off` | Remove ground cracks and turf marches, bark parallax, wall relief and column fluting. Retain base textures. |
| `edges-off` | Remove the five terrain depth taps. |

List suppression covers Bevy forward opaque and alpha-mask phases. Material
switches cover Durham ground, urban surfaces, column shafts, indirect trees
and grass where applicable. Other materials, including standard Bevy PBR,
are unchanged. Existing `MAYBRAID_SKIP_CAMERA_DRAWS` controls still work.

## Default and experimental paths

Linear fog starts at 700 m on the world camera. Fully clear pixels skip
scattering. In the transition the ground evaluates Bevy fog on black once
and reuses its additive contribution and transmission for lit and palette
colors. Tone mapping still affects only the lit layer. Other falloffs keep
Bevy's original evaluations. Disabled edge ink skips the depth taps. Tiny
crown interiors whose coverage is analytically constant skip pigment
lookups in the depth shader. The color pass retains them.

Shared depth is preferred. It mirrors the actual queued presenters and reuses
the existing indirect lists and camera vertex programs. Only single-sample
depth-only cameras with compatible ready pipelines participate. Core
crowns, occlusion-culling views and auxiliary attachment configurations
keep local rendering. The main foliage command skips local coverage only
when its view encoded the earlier draw. The resulting copied depth is also
visible to terrain edges and grass parting. Shadows keep independent lists.

The shared path keeps the full foreground line and limits background ink
to 34% of its original strength after saturation. The [latest review](../grove-flow/README.md)
covers both the depth change and grass distribution.

## Historical Area 1746 visual check

These pairs show the archived #1737 clustered control on the left and
the shared-depth experiment on the right. Both used software Vulkan at
800 × 450 with the noon sun paused, Sharp and Low proxy shadows.
The local capture harness temporarily muted the camera during streaming
and increased the spawn budget. It is unsuitable for performance timing.
Camera translations and rotations matched exactly. All three pairs
reported identical selection counts at generation 1523 and zero overflow.

| View | Near / mid / far wood | Near / mid / far foliage |
| --- | --- | --- |
| [Grass](noon-grass.jpg) | 32 / 56 / 3591 | 118 / 192 / 1677 |
| [Crowns](noon-crowns.jpg) | 0 / 45 / 2868 | 122 / 162 / 900 |
| [Forest](noon-settled.jpg) | 48 / 442 / 7444 | 151 / 247 / 5933 |

The ground view retained grass. The initial grass readbacks after camera
activation matched at 40,936 / 4,920 / 2,387 indirect instances. This
does not resolve the intermittent loss on Metal. Look closely at foliage
against the cliff. Shared depth introduces a dark fringe consistent with
the terrain edge filter reading tree depth. Compare with and without
`edges-off` before considering a change to the default.
