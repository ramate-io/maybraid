# Local meanders: visual review

The seed 42 east reach gains readable local curvature, but this remains an incremental improvement: broad engineered valley corridors, regular banks, straight tributaries, and abrupt joins remain. Higher turn counts alone do not establish natural-looking rivers. The original north and west cameras mostly reveal route relocation; they are retained rather than presented as proof of better bends.

## Matched rendered views

All pairs put published #1700 on the left and this revision on the right. The first three locations were selected before viewing the revision. Cameras, seeds, shader time, layout and resolution match within each pair.

| View | Observation |
| --- | --- |
| [Seed 42 east inlet corridor](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-east-inlet-pair.png) | The former diagonal strip acquires a visible shallow bend. Width and flanks remain regular. The conspicuous old lower-right join moves outside the frame; this does **not** prove the join is repaired. |
| [Seed 42 north plain, original camera](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-north-plain-pair.png) | The channel moves toward the frame edges. Useful relocation evidence, poor evidence of bend quality. |
| [Seed 42 confined western range](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-west-range-pair.png) | The channel moves toward the upper edge. The regular valley cross-section remains prominent; a hydraulically gentle channel here is still surrounded by steep relief. |

The [supplementary north-centered pair](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-north-centered-pair.png) shows a shallow local reversal across the middle of the frame. It remains a wide regular corridor with modest waviness, not a series of pronounced loops. This wider framing was chosen after observing relocation and is applied equally to both versions. The [supplementary seed 127 pair](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-strong127-pair.png) shows a smooth shallow S/reversal versus the straighter old run, together with substantial relocation. Even this higher-response route does not show dramatic looping in the captured span. Seed 127 was explicitly selected from the metrics, using the baseline route midpoint rather than an image-selected favorable bend; it is not representative random coverage.

## Four preselected seeds

These are the same four seeds used in the previous terrain review, not a statistical sample. Links reuse the already tracked baseline maps.

| Seed | Published #1700 | Revision | Assessment at 40.96 km scale |
| --- | --- | --- | --- |
| 42 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-seed42-drainage-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-after-seed42-drainage-wet.png) | Western corridors gain broader turns; north/east local bends remain subtle. Lake footprint stays comparable. |
| 71 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-seed71-drainage-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-after-seed71-drainage-wet.png) | The central northern corridor changes from a long near-straight run to a broader bend. The allocation-scale network and straight terminal reaches remain obvious. |
| 127 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-seed127-drainage-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-after-seed127-drainage-wet.png) | Local changes do not erase long straight corridors or regular lake-entry geometry. |
| 256 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/world6-seed256-drainage-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-after-seed256-drainage-wet.png) | Long diagonal and curved valley corridors still dominate; small channel deviations are secondary. |

Several small tributaries become straighter after removal of the earlier whole-route S preference. More local reversals can coexist with lower overall sinuosity. The maps do not support a claim that every stream now meanders strongly.

## Realism and exploration

The east bend and seed 127 reversal create more varied near-bank routes than their previous straighter strips. That offers a plausible improvement in local route choice and sightlines, but these are static aerial/oblique inspections, not walking or navigation tests. The broad V-shaped grading and regular banks still read as authored corridors. Straight lake joins, terminal hooks and angular junctions remain limitations; this is not an erosion simulation or a completed natural-river treatment. The busy terrain material and inherited water presentation also make small bank changes harder to read.

## Reproduction and limits

[Capture metadata](evidence/meanders-captures.json) contains exact scene selection, argv, ground probes, mesh counts and image hashes. Baseline is commit `442fbb23b478daa61fe1c67870731e0582e4678e`, executable SHA256 `70f8c742f862a6d24c9c6a776f65731a265447701eca8202cba140cbffe0bb11`. Revision executable `durham-meanders-2` SHA256 is `8c7a262681f507bf87116830680d3208103ef4462b913ca61cb5531514f0f778`; its production source is the same PR change containing this report. Both use the shared #1698 water material, independently of #1699's shader work.

The original close views use 320 m cells, resolution exponent 5 (10 m nominal pitch), radius 5, 960×540, time 2. The wider north-centered comparison uses 640 m cells with exponent 5 (20 m pitch), radius 4. No image warping or scene edits were applied; pair composition only adds labels. Separate runtime caches were used. Positive stable mesh counts are a settling heuristic, not proof of complete streaming.

Overview command: `overview --seed SEED --center 20480 20480 --extent 40960 --pixels 768 --drainage`. These coarse samples evaluate production regional terrain plus basin/hydro composition, omitting Jersey, pocket water, final meshes and shaders. At roughly 53 m sample spacing, modest channel deviations may occupy only a few pixels. The exported SVG contains exact route polylines, but its companion CSV levels are endpoints only: those artifacts cannot establish per-segment hydraulic slope percentiles. The separate [channel metrics](channel-metrics.md) obtain hydraulic profiles directly from baseline and revised production plans.

All ten captures completed with positive mesh counts; logs contained no error-level messages, panics or missing shader/attribute failures. Captures used Vulkan llvmpipe software rendering. They establish appearance under that renderer, not hardware performance.
