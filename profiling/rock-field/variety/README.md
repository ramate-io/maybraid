# Forest floors and outcrops

This review uses the shared-depth grove renderer from `e46b0991c` with
the composition changes in `32c8761e2` and rocks in `d42906010`.
The Discovery screenshots use software Vulkan with Sharp, Low shadows,
proxy canopies and GPU vegetation. Rocks remain opt-in.

## Forest composition

| Camera | Earlier grove build | Current build with rocks |
| --- | --- | --- |
| Grass | ![Earlier field](../../grove-flow/noon-grass.png) | ![New field](noon-grass.png) |
| Clearing | ![Earlier clearing](../../grove-flow/noon-settled.png) | ![New clearing](noon-settled.png) |
| Overhead | ![Earlier crowns](../../grove-flow/noon-crowns.png) | ![New crowns](noon-crowns.png) |

The [cell comparison](cells.csv) samples the 128 × 128 grid of forest cell
indices from −64 through 63 on each axis. For each `ForestExtent` centre,
run `select_layering` and `select_layers` with the runtime `ForestSelection::default().noise`
and each revision's layer weights. Count a cell when its tuft selection
is present. All three other layer selections match cell for cell.

The corrected sample uses the forest frequency of 0.0005. The earlier
sample used generic noise defaults. Cells with a tuft recipe grew from
7,864 to 12,307. Riparian grew from 0 to 1,280 and Mi Robles from 440
to 1,493. Owls Desert, Suns
Barren and Old Nevada kept their previous counts. A selected cell can
still include gaps, sparse scrub and blended edges. These counts measure
habitat selection before placement or visibility tests.

## Formation studies

Each image uses a generated 96 m patch, fixed directional lighting and
the regular rock and grass renderer on a flat meadow. The example holds
terrain and habitat constant so the effects of strike, profile and
material are easier to compare. It does not run Discovery streaming.

| Seed | Formation | Seed | Formation |
| --- | --- | --- | --- |
| 11 | ![Greenstone fins](greenstone-fins.png) | 19 | ![Iron-rich fins](iron-fins.png) |
| 6 | ![Sandstone shelves](sandstone-shelves.png) | 43 | ![Slate crag](slate-crag.png) |
| 51 | ![Ochre tor](ochre-tor.png) | | |

```sh
MAYBRAID_ROCKS=on cargo run --locked -p terrain-rock-field --example outcrop -- 11 /tmp/fins.png
```

A seed without an outcrop in cell (0, 0) cannot be framed by this example.
The choice of formation, support heights and gross solids comes from the
CPU. The same GPU vertex program shapes camera and shadow silhouettes.
The fragment shader adds broken mineral seams near the camera. The two
decorative chips per block consume the original GPU slots.

## Discovery reproduction

```sh
MAYBRAID_EXPERIMENT_TREE_FIELD=gpu MAYBRAID_ROCKS=on \
MAYBRAID_RESOLUTION=800x450 MAYBRAID_VISUAL_STYLE=sharp \
MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_VSYNC=off \
cargo run --locked -p maybraid --bin maybraid -- --start-at=1746.8,1037.9
```

In Discovery use `sky noon`, `sky pause` and `mode free`. Wait for residency
and issue `diagnostics camera` with the five values for each view.

| View | X | Y | Z | Yaw | Pitch |
| --- | ---: | ---: | ---: | ---: | ---: |
| Grass | 1746.8 | −350.35 | 1040 | −2.56 | −0.12 |
| Clearing | 1763 | −347.5 | 1053 | −2.45 | 0.055 |
| Overhead | 1782 | −325 | 1030 | 3.12 | −0.31 |
| Tower | 1733 | −342.5 | 1008 | −1.816 | −0.20 |

The disposable capture launcher temporarily disabled cameras during world
startup, used a fixed clock during that interval and increased the chunk
spawn budget. It restored the cameras and automatic clock before capture.
These are visual checks. Native GPU time, actor cost and the impact of
the increased grass coverage still need measurement.

## Settlement regression

| Original placement during this pass | With settlement exclusion |
| --- | --- |
| ![Fin crossing the wall](tower-before.png) | ![Tower after pad exclusion](tower.png) |

The first run sampled the Durham surface under a Richmond development.
This left rocks visible through the walls and above the cleared ground.
The second run waited for the published padded cell. The worker rejected
blocks overlapping the pad or its grading skirt before exporting the
structural patch to rendering, gameplay queries and physics. All 81
owners loaded in both runs. The resulting count fell from 297 to 247
structural blocks. The first run predates the last refinements to mineral
seams, chip placement and shelf layout, so use this comparison to check
the tower intersection. It does not isolate material changes.

The conservative exclusion can leave open space around structures. Rocks
still share the landscape with vegetation, so grass or roots can clip
into rock faces. Collision uses inset boxes. The high-detail silhouette
and the decorative chips are visual.
