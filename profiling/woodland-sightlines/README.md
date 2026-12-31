# Cover at walking height

See also the [river and forest overlooks](overlooks/README.md) from the combined pass.

The upper layer chooses a tree more often in ten forest recipes. Once chosen, its stand age varies across the grove boundary. Mature oaks spread more than their young neighbours. The original roots, planted rows, dry scrub and oversized emergent trees retain their placement. The placement feeds both physics and the GPU descriptors.

One-segment grass cards keep two planted corners, distinct roots and a more upright tip. The first four lanes of each bed continue the same stalks across the transition. Full beds keep about two stems per site on average through 72 m before receding into the ground wash at 90 m. Candidate counts, maximum lanes and the cutoff stay fixed. More visible blades can increase raster cost.

## Rock distribution check

These are synthetic slope samples. They measure placement before settlements, water and visibility culling. For each grade the probe generates 4,096 owners of 96 m each with seed 42 and counts owners with at least one block whose centre Y plus half height rises at least 1.8 m above the bed directly beneath its centre. This is a simple height estimate that ignores tilt and surface taper.

| Rise per metre | Previous placement | New placement | Most blocks in one new patch |
| --- | ---: | ---: | ---: |
| 0 | 2,704 | 3,185 | 22 |
| 0.35 | 2,307 | 2,816 | 22 |
| 0.67 | 1,119 | 3,102 | 17 |
| 0.98 | 915 | 3,008 | 14 |

All measurements use the same placement code as Discovery. Run the probe from a checkout of either revision using the public terrain rock field API.

```rust
use terrain_rock_field::{Patch, Surface};
for grade in [0.0, 0.35, 0.67, 0.98] {
    let mut count = 0;
    let mut peak = 0;
    for x in -32..32 {
        for z in -32..32 {
            let patch = Patch::generate(42, (x, z), |p| {
                Ok(Surface { bed: grade * p.y, water: None })
            }).unwrap();
            assert_eq!(patch.overflow, 0);
            peak = peak.max(patch.blocks.len());
            count += usize::from(patch.blocks.iter().any(|b| {
                b.center.y + b.half.y - grade * b.center.z >= 1.8
            }));
        }
    }
    println!("{grade} {count} {peak}");
}
```

## Area 1746 in Discovery

Captured at noon on Linux software Vulkan at 1024 × 576 with Sharp, Low shadows, proxy canopies and GPU vegetation. Use `--start-at=1746.8,1037.9` and the same four free-camera poses as the [rock survey](../rock-field/variety/README.md). A disposable launcher paused camera drawing during startup and gave streaming extra time. These images show the game after streaming, without the HUD. They do not measure performance.

| [Grass bed](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/noon-grass.png) | [Settlement canopy](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/noon-settled.png) |
| --- | --- |
| [Looking across the grass bed](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/noon-grass.png) | [Mature trees against the roofline](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/noon-settled.png) |

[Elevated view](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/noon-crowns.png) shows the breaks in the grass at distance. Some background trees appear detached against the canyon walls. Root contact at that distance remains unverified.

[Tower view](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/woodland-sightlines/edge.png) looks across a lower, more open stand inside the settlement.
