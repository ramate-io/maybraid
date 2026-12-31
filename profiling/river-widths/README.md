# Wet width and downhill flow

The wet channel now contracts and broadens along each reach. Distance along the full course drives smooth, seeded variation on scales of at least 400 m. Bend strength and discharge moderate the narrowing. Endpoint widths stay fixed. The previous width remains the maximum reserved footprint, so the change tends to narrow the channel overall.

[Measured cross sections](cross-sections.csv) cover 6,776 stations on 335 rivers. The median difference between a reach's 90th and 10th percentile widths was **11.79% of its median width**. The survey bisects the actual boundary of the main channel on both banks, including adjoining segment caps. It excludes side channels, lake interiors, endpoint tapers and ambiguous transects into another arm. It uses up to 21 sections per reach and requires at least 12. These measurements describe the wet footprint. The width of the deepest part of the bed also depends on the bend profile.

[Width comparison at the highest measured spread](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-widths/seed19-16580.png)

## Paired captures

Left panels show [river landscapes](../river-landscapes/README.md). Right panels show variable width and more even sampling along a side channel. The water material is unchanged. The maps use `overview --drainage --pixels 512` with identical centres and extents. They show hydraulic geometry and omit the surface material. The renders use the playground's software Vulkan path.

| View | Centre X, Z and extent in metres | What it tests |
| --- | --- | --- |
| [Seed 19](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-widths/seed19-16580.png) | 16580, 36950 over 2300 | Selected for the largest measured relative variation. The full reach spans 85.7–104.1 m between P10 and P90. |
| [Seed 127](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-widths/seed127-16780.png) | 16780, 6630 over 1730 | An ordinary, subtler change beside an oxbow. |
| [Seed 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-widths/seed42-15000.png) | 15000, 3340 over 1820 | A small tributary with a fixed start. |
| [Seed 256](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-widths/seed256-34800.png) | 34800, 12400 over 2050 | A connected side channel. Resampling by distance removes a sharp corner from clustered vertices. |
| [Seed 256](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-widths/seed256-26000.png) | 26000, 14000 over 3300 | Overlapping river courses. Width variation cannot solve the crossing. |
| [Seed 42](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-widths/seed42-24482.png) | 24482, 3264 over 1300 | Worst uphill sample, near the centre of the frame. |

The [matched valley render](https://github.com/ramate-io/maybraid/blob/ae70cf28c5962cace65a1f9ac65e1d3d35854c82/profiling/river-widths/seed127-valley.png) uses seed 127 at 800 × 450 and shader time 2 seconds. It holds the camera at (3516.2854, 1500, 31284.367) and the target at (3110.7048, −58.27377, 30700.84). The terrain settings match the [earlier capture](../river-landscapes/evidence/landscape-capture-metadata.json). The right panel used renderer SHA256 `5762282a3dea22a1df5fbf82325ab0455f501f2d62df4b882386b959063cfe61`.

## Where water rises

The graph solves shared endpoint elevations in downstream order and constrains subsequent levels using the available drop. The default 0.0007 grade is a target minimum, equivalent to 0.7 m per kilometre. Local grades may be much steeper. Lake interiors stay level. The bed can rise downstream as a pool shallows.

The [runtime audit](downhill.csv) compares pairs of resting water levels along the main path, generally 10 m apart and clipped at endpoints. It includes regular samples, segment joins and extra stations near graph endpoints, and excludes lake interiors. The [coverage table](coverage.csv) records exclusions and deviations. A rise exceeding 0.02 m counts as uphill. The test samples the actual world water field before animated displacement. Its endpoint sampling deliberately overrepresents junctions, so these fractions do not estimate the percentage of river length flowing uphill.

| Variable-width build | Sampled pairs | Rises over 2 cm |
| --- | ---: | ---: |
| All exposed | 10,093 | 250 |
| Within another reach's nominal corridor | 1,899 | 250 |
| Near an endpoint | 2,279 | 163 |
| Single contributor away from other reaches and junctions | 2,694 | 0 |

Categories overlap. All 407 planned courses pass the nonascending test. All 250 runtime reversals had multiple surface contributors. The largest rise was **48.49 m** on seed 42, from XZ (24484.14, 3259.41) to (24479.42, 3268.23). A reach can cross another at a different hydraulic level. The local weighted blend can then climb sharply along one of them. The visual current can still follow the authored axis when the local downhill component vanishes. This remains an open routing problem.

Running the same diagnostic on [#1700](downhill-1700.csv) found 281 rises among 9,148 pairs (3.07%), with a maximum of 62.15 m. The current result is 250 of 10,093 (2.48%). Course geometry and sample locations changed, so the percentages describe these two builds rather than matched hydraulic stations. The worst rise on seed 42 increased from 38.97 m to 48.49 m even as the worst result across all seeds decreased.

Resolve unrelated crossings before authoring special drops. Where channels meet, give them a shared junction and solve their levels together. Otherwise route them apart. The [planned grade measurements](../river-landscapes/measurements.csv) already include 13 courses with at least one segment steeper than a 1:1 drop. A very short segment can produce a large ratio. That statistic alone cannot identify waterfalls. A sustained steep reach can use resting grade, speed and depth to drive rapids. A concentrated fall needs a designed lip, falling sheet and receiving pool. High fragment steepness by itself can also come from a passing wave.

## Reproduction

The six-package suite passed 311 tests with eight ignored. The ignored downhill audit was run separately. The playground build and the world dependency check passed. The [performance samples](performance.csv) use the same development-build diagnostic as the preceding stack.

```sh
cargo test --locked --no-fail-fast -p render-item -p terrain-stamps -p terrain-watersheds -p terrain-shaders -p durham -p durham-playground
cargo test --locked -p durham --lib evaluated_channel_surfaces_report_downhillness -- --ignored --nocapture
cargo test --locked -p durham --lib wet_width_changes_inside_seeded_reaches -- --nocapture
cargo check --locked -p maybraid-world
```

Three diagnostic runs on four seeds measured median cold planning at 95.8 ms and warm lookup at 1.18 µs. Filtering out distant rivers once per side path and reusing valley projections reduced median feature realization from 15.1 ms in the [initial width build](performance-before-filtering.csv) to 5.36 ms. The [#1700 baseline](../river-landscapes/performance-1700.csv) took 2.08 ms. Median terrain and water sampling still costs 13.23 µs per query against 10.27 µs on #1700. The width captures predate this filtering optimization. The measured checksums, wet transects, side-water depths and downhill audit are unchanged after filtering.
