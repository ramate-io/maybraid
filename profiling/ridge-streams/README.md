# Tributaries at the valley wall

In seed 71 the main river cuts a broad valley several kilometres upstream of its junction with a smaller stream. On [#1705](https://github.com/ramate-io/maybraid/pull/1705), that stream still follows the original high ground. Its banks form a long wall across the new valley floor.

The revised planner visits larger rivers first. Where the main valley cuts below the tributary's water, the planner solves the descending water profile again using the excavated ground. It keeps the endpoints and channel course fixed. Lake inlets and outlets retain their existing profiles.

[Original stream on a raised bank at left and revised stream descending to the valley floor at right](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/ridge-streams/ridge.jpg)

At this wall the existing waterfall detector identifies an 86 m drop over about 104 m of horizontal run. It reads as a steep cascade. The renderer uses the existing water material.

[Same junction before and after lowering tributaries](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/ridge-streams/confluence.jpg)

The [survey](valley.csv) covers the northern tributary between world Z 71.6 and 73.6 km. Values are rounded to metres. Ground includes the broad terrain stamps before local channel carving and bank containment. At these 24 sample positions the largest positive difference between the planned water surface and graded ground falls from 141 m to zero at this precision. This checks the terrain support for the stream independently of the water shader.

## Reproduce the two views

Run from the repository root on each revision with a display available. Both frames use seed 71, shader time 2 seconds and 64 terrain meshes. The upper edge of the rendered patch is visible against the sky in the close view.

```sh
cargo run -p durham-playground -- capture --width 960 --height 540 --res2 5 \
  --warmup-seconds 6 --timeout-seconds 620 --output captures/ridge --time 2 \
  --seed 71 --cell-size 640 --radius 4 --camera 23930 940 72900 --target 25400 -130 71300
cargo run -p durham-playground -- capture --width 960 --height 540 --res2 5 \
  --warmup-seconds 6 --timeout-seconds 620 --output captures/confluence --time 2 \
  --seed 71 --cell-size 1280 --radius 4 --camera 25300 2390 77800 --target 25315 -150 75290
```
