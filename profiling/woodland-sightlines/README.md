# Cover at walking height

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
