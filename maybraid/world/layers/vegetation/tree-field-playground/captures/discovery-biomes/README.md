# Discovery in the game world

The [archived gallery](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/maybraid/world/layers/vegetation/tree-field-playground/captures/discovery-biomes/README.md) compares the original survey at `a209e20` with the first pass at identical camera positions and angles. Each camera table’s `file` column is relative to that table’s directory in the [archive](https://github.com/ramate-io/maybraid/tree/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/maybraid/world/layers/vegetation/tree-field-playground/captures/discovery-biomes).

| Survey notes | Camera positions |
| --- | --- |
| Original survey and first pass | [In-world views](cameras.csv) |
| [Landscape comparisons](landscapes/README.md) | [Landscapes](landscapes/cameras.csv) |
| [Large rocks and dunes](formations/README.md) | [Formations](formations/cameras.csv) |
| [Regional survey](atlas/README.md) | [Atlas and vegetation layers](atlas/cameras.csv) |

See also the [controlled forest comparisons](stands.md). Biome names refer to the cell under the camera. Nearby cells can contribute trees, shrubs and grass.

To use the interactive gallery, run these commands from the repository root and open the printed file locally.

```bash
gallery=$(mktemp -d)
git archive ae70cf28c5962cace65a1f9ac65e1d3d35854c82:maybraid/world/layers/vegetation/tree-field-playground/captures/discovery-biomes | tar -x -C "$gallery"
echo "$gallery/atlas/index.html"
```

## Capture notes

Discovery rendered these PNGs directly at noon, starting with a fresh save for each site. Both sets use 1024 × 576, software Vulkan, low shadows and proxy canopy shadows. The survey used Sharp. The new runs let the game select the preset automatically and recorded a 1024 × 576 render target.

For runs with mesh counts in the camera table, a temporary launcher delayed drawing while terrain streamed in and adjusted loading budgets. The table records the lowest mesh count and the highest terrain entity count from the frame before each screenshot request through readback. Matching counts mean every tracked terrain entity had a mesh throughout that interval. Blank counts indicate a regular game run without the counter. Vegetation and water can still load separately. The distant waterline differs in some views.

The settlement generator reported errors at Lush Jungle and Fruit Plains. Some buildings may be missing at those two sites.

[Camera positions and capture frames](cameras.csv) use metres for X, Y and Z and radians for yaw and pitch. For a repeat visit, start Discovery at the listed X and Z, switch to free camera, then use `diagnostics camera X Y Z YAW PITCH` with agent diagnostics enabled.
