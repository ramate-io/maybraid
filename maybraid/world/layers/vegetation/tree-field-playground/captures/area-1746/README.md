# Discovery sun shadows in Area 1746

The before image is [87ec097](https://github.com/ramate-io/maybraid/commit/87ec0978c85a0e5d5dfa03f3f7aa9fa5db90bfd7).
Both runs use the High sun maps and default canopy mode. Compare the sand around
the trunks, shaded grass and crown edges. The cameras, projection and clock
match for the noon comparisons. Wind, NPCs, distant cliffs and building surfaces
can vary as the world streams. The golden-hour view shows the valley in shade.

These are unedited 960 × 540 Sharp screenshots from Linux software Vulkan.
The capture build used an 80 ms scene spawn budget and logged render snapshots.
The replay sets a diagnostic health override so that the player stays alive.
Allow time for the local wood and grass layers to load. Use a fresh directory
for each run since the script writes PNGs to the working directory.

```sh
MAYBRAID_SHADOWS=high MAYBRAID_CANOPY_SHADOWS=proxy \
MAYBRAID_EXPERIMENT_TREE_FIELD=gpu MAYBRAID_VISUAL_STYLE=sharp \
MAYBRAID_RESOLUTION=960x540 MAYBRAID_SAVES="$(mktemp -d)" \
/path/to/maybraid --agent-script /path/to/replay.jsonl \
  --agent-diagnostics --agent-exclusive --agent-quit
```

## Shadow triangle budgets

These are the candidate counts from the render snapshot available at the noon
settlement screenshot request, before GPU compaction. The two budget columns
apply the [indirect index counts](../../../tree-field/src/shaders/finalize.wesl)
to identical candidates. The detailed near-cascade bounds test can reduce
the submitted geometry further.

| Sun cascade | Branches | Foliage | Full triangles | Default triangles |
| --- | ---: | ---: | ---: | ---: |
| 0 | 15,666 | 8,893 | 2,659,200 | 707,200 |
| 1 | 15,666 | 8,893 | 1,333,840 | 49,118 |
| 2 | 70,943 | 39,122 | 2,983,740 | 220,130 |
| 3 | 167,145 | 81,822 | 6,615,780 | 497,934 |
| Total | | | 13,592,560 | 1,474,382 |

This measures geometry budgets only. Use a native GPU trace to compare frame time,
fragment cost, selection dispatches and shadow bandwidth.
