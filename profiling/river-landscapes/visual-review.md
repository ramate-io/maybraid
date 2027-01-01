# River landscape comparisons

Seed 127 gives the clearest sense of how the new bends would change a journey along the water. In the valley view, the river turns twice where the previous channel ran almost straight. From lower down, there is now a stretch of exposed bank and the bend hides what lies ahead. Seeds 42 and 256 still have conspicuously straight corridors.

[Two bends in the western valley on seed 127](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/seed127-valley-pair.png)

## Rendered views

Each left panel shows #1700. Each right panel shows the river landscape changes through the side-channel pass. The later wet-width changes have their own captures. Cameras, seeds, shader times and mesh settings match within each pair.

| Pair | Observation |
| --- | --- |
| [127 near](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/seed127-near-pair.png) | The channel has moved away from the fixed camera. The newly visible low bank opens a sightline along the river. Its edge still looks jagged. |
| [127 valley](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/seed127-valley-pair.png) | Alternating bends expose two inner banks. The wet channel still looks quite uniform in width. |
| [42 valley](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/seed42-valley-pair.png) | Bank projections are smaller. The long straight reach remains. |
| [314 valley](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/seed314-valley-pair.png) | The dominant course runs almost vertically across the image where the old channel crossed diagonally. Rerouting accounts for much of the difference. |
| [256 valley](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/seed256-valley-pair.png) | The confined diagonal channel and its high wall remain close to the baseline. |
| [42 low](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/seed42-low-pair.png) | The camera was 1.7 m above ground on the original bank. The new terrain at that position is lower, placing the same camera 31.0 m above ground. This explains much of the new river visibility. Only the baseline is at player height. |

## Eight regions

The [regional comparison sheet](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-topology-comparison.png) summarizes the eight selected seeds. Each map covers 40.96 km at roughly 53 m per sample. The maps include regional terrain, basin grades and hydraulic corrections. They omit Jersey detail, pocket water, final meshes and shaders. Deep blue saturates at 40 m, so equal colours can hide substantial depth differences.

| Seed | Baseline | Snapshot | Regional observation |
| --- | --- | --- | --- |
| 42 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-after-seed42-drainage-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-after-seed42-wet.png) | Familiar overall arrangement. Local bank/path changes do not erase long engineered corridors. |
| 71 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-after-seed71-drainage-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-after-seed71-wet.png) | Central and eastern connections change, but several large graded corridors and geometric junctions remain. |
| 127 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-after-seed127-drainage-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-after-seed127-wet.png) | Main lake and broad network remain comparable. The near view is more informative about usable-looking bank space. |
| 256 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/world-refinement/evidence/meanders-after-seed256-drainage-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-after-seed256-wet.png) | The conspicuous northeast diagonal corridor remains. Local changes do not eliminate this engineered regional pattern. |
| 7 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-before-seed7-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-after-seed7-wet.png) | Northern routing moves west and gains a broad connecting corridor. Strong cut flanks persist. |
| 19 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-before-seed19-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-after-seed19-wet.png) | More local variation appears on the central eastward tributary. The long northern diagonal remains conspicuous. |
| 314 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-before-seed314-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-after-seed314-wet.png) | Eastern drainage is reorganized around the plateau, with more north–south routing in the inspected location. Southern junctions still look geometric. |
| 4096 | [Before](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-before-seed4096-wet.png) | [After](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-landscapes/evidence/landscape-after-seed4096-wet.png) | Central fan-like connections and the broad eastern corridor remain prominent. |

## Capture method

The [baseline selection](evidence/baseline-selection.json) records stations and ground probes. The seed 71 station landed on a tributary source. The matched render set concentrates on the more informative river and valley views. The regional review retains all eight seeds.

[Capture metadata](evidence/landscape-capture-metadata.json) includes renderer hashes, commands and scene diagnostics. [Overview metadata](evidence/landscape-map-metadata.json) records the settings for the maps. The baseline uses commit `b75e3116bec66669a5de9a6e1cd100323486692c`. Both sides use #1698's water material. The separate #1699 shader changes are absent from this stack.

The valley views use 480 m cells with a nominal mesh spacing of 15 m. The near and low views use 160 m cells at 5 m spacing. All pairs use radius 4, resolution 800 × 450 and shader time 2 seconds. They were rendered with software Vulkan and llvmpipe. Stable mesh counts serve as a settling heuristic. Frame edges can expose the finite terrain patch. The static views leave walkability and streaming performance untested.
