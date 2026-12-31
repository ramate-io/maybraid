# Channel geometry regression and diagnostic

The production-plan test covers seeds 42, 71, 127, 256, 7, 19, 314 and 4096. It obtains the same `DrainageComplexCell` graph as the worker, then checks final channel endpoints against graph junction positions and levels, finite owner-bounded geometry, nonascending hydraulic grade bounded by endpoint levels, and absence of proper self-intersections. It confirms that no fine terrain or pre-watershed terrain cells were generated. The graph's existing validity check also covers feature support bounds.

## Independent measurements

Sinuosity is full channel length divided by its endpoint chord. Channel/valley length ratio distinguishes channel bending from the curvature already present in the coarse valley. Maximum lateral deviation is relative to the endpoint chord; it is not an envelope guarantee or a bank-clearance measurement.

Bend counts resample the final channel by arc distance at 250 m and 1,000 m, rather than counting authored or hydraulic split vertices. Consecutive turns of the same sign form one bend if their accumulated turn is at least 10 degrees. Turns below 0.25 degrees are ignored to suppress numerical jitter. The reported bend span is the mean length of contributing resampled intervals, not a physical wavelength estimate. The metric calibration test confirms invariance under collinear subdivision and recognizes multiple reversals and a crossing.

Each reach gets 31 fixed interior surveys along its valley path. Longitudinal slope uses a 250 m centered chord; near and far relief compare the center with both sides at 250 m and 1,000 m. These are native **regional terrain** measurements, not hydraulic grade or the final graded valley floor. Keeping them separate identifies flat native floors near tall walls without treating the entire transverse relief as channel confinement. The `gentle_high_wall_stations` count uses local longitudinal slope below 0.018, near relief below 30 m, and far relief above 280 m. It is descriptive, not a routing policy or a universal meander requirement.

The `hydraulic_gentle`, `hydraulic_steep`, and `hydraulic_mixed` labels use median local authored valley-level slope: below 0.018, at least 0.05, or between. The fixed dry-floor clearance does not change this gradient. Native longitudinal slope is reported separately. Both slope measures include P90 so a low median cannot hide steep segments. A hydraulically gentle route is not necessarily laterally unconfined; the near/far native-relief columns and routing envelope diagnostics address that separate question. The separate maximum hydraulic grade is reported without imposing an arbitrary universal cap on legitimate cascades.

## Acceptance limits

No global sinuosity minimum is imposed on steep ravines. Synthetic flat-floor/high-wall and steep-floor routing fixtures belong to the routing implementation tests; production diagnostics provide independent multi-seed geometry and invariant evidence. A native valley can turn substantially without the final channel containing smaller bends, so improved whole-route sinuosity alone is insufficient. Conversely, more vertices do not establish more readable bends.

The old model has one path for both valley and channel, so its baseline channel/valley length ratio is exactly one. The new model should be evaluated on the separate final channel and valley paths. Whole-reach geometry includes hydraulic connections through lake interiors; its bends are not all exposed river bends. Local hydraulic summaries can include held-flat lake portions, so the median alone must not be used to call an entire reach gentle. Final visual captures are still required to establish readable channel behavior at exploration scales; sampled geometry is not a substitute for that review.


## Measured baseline

The definitive pre-change run is `/tmp/meanders-before-metrics2.log`, preserved as [per-reach measurements](channel-before-metrics.csv). The geometry calibration and eight-seed production-contract tests passed. This is the old shared valley/channel path, before separate channel construction; no timing benchmark is claimed.

| Hydraulic class | Reaches | Sinuosity P50 / P90 | 250 m bend count P50 / P90 | Bend span P50 / P90 (km) |
| --- | ---: | ---: | ---: | ---: |
| gentle | 294 | 1.049 / 1.106 | 2 / 3 | 2.25 / 5.00 |
| mixed | 16 | 1.066 / 1.106 | 2 / 2 | 1.25 / 2.00 |
| steep | 72 | 1.097 / 1.106 | 1 / 2 | 1.25 / 3.25 |

There are 382 reaches: 47 each for seeds 42 and 19, and 48 each for 71,127,256,7,314 and4096. Of the 294 reaches with a gentle hydraulic median, 277 have native median slopes of at least 0.05. This demonstrates why the two slope measures cannot be substituted for each other. Only 173 reaches have hydraulic P90 below 0.018; median classification must not erase the remaining reaches' steep sections or held-flat lake portions.

Baseline bends are broad: the hydraulically gentle population has median two qualifying bends and median contributing span 2.25 km. Channel/valley length ratio is identically 1 because the old model has one path. The after comparison must show where bounded channel-scale variation appears relative to those same valley paths, not merely claim that overall route sinuosity increased. The extra actual-composition wet probes are a separate test added after this baseline run; their result is not included in the baseline passing claim above.


## Additional integration guards

Two focused tests accompany the routing split. `moving_channel_does_not_move_the_broad_valley_grade` perturbs an interior channel vertex by 10 m inside reserved support and checks that broad-grade samples stay exactly unchanged while the hydraulic field changes. This guards the architectural separation rather than prescribing an implementation formula.

`composed_channel_bend_apices_and_midpoints_remain_wet` selects two exposed channel reaches for each of seeds 42,71,127 and 256: the largest channel/valley offset, plus a separate reach with strongest grade. It samples each selected apex and its two neighboring segment midpoints through actual `Terrain` and `HydroComplexCell`, including Jersey, grading and pocket interactions. The 24 probes require finite surface-minus-bed depth of at least 2.9 m, matching the 3 m reserved channel clearance with numerical tolerance. They generate fine composition cells deliberately but no meshes. The independent planning test still requires zero fine cells. These are bounded representative probes, not a proof over every wet column.

All four focused tests passed in `/tmp/meanders-after-metrics2.log`. The final union run (`/tmp/meanders-tests3.log`) reports 291 passed, zero failed and seven ignored across its test suites, including 107 Durham passes. The 24 actual composed probes had minimum wet depths 8.0 m for 42/71/127 and 3.0 m for 256. This checks analytic composition; rendered mesh continuity remains a separate visual check.


## Final candidate2 measurements

[After measurements](channel-after-metrics.csv) contain only the final bank-refined, lake-protected candidate2 from `/tmp/meanders-after-metrics2.log`. Geometry and survey definitions match the baseline, and all 382 reach keys match. The table keeps **baseline hydraulic class membership fixed**, so moving a route between classes cannot masquerade as an improvement. `250 m turns` means qualifying signed-turn runs, not authored bend-lobe count; one asymmetric lobe can contain multiple turn runs.

| Fixed baseline class | Reaches with authored bends / total | 250 m turns P50 / P90, before → final | Turn span P50 / P90 (km), before → final | Final channel/valley length ratio P50 / P90 |
| --- | ---: | --- | --- | --- |
| gentle | 229 / 294 | 2 / 3 → 3 / 9 | 2.25 / 5.00 → 0.71 / 1.50 | 1.00487 / 1.02532 |
| mixed | 9 / 16 | 2 / 2 → 1 / 3 | 1.25 / 2.00 → 0.50 / 1.00 | 1.00118 / 1.00975 |
| steep | 3 / 72 | 1 / 2 → 0 / 1 | 1.25 / 3.25 → 0.00 / 1.00 | 1.00000 / 1.00000 |

The fixed gentle cohort's total sinuosity decreases from 1.049/1.106 (P50/P90) to 1.025/1.099 because the old broad periodic route preference was removed. Its smaller turn count increases and characteristic contributing span decreases. Maximum authored amplitude per reach is now 91.8/171.5 m (P50/P90) for that cohort. This supports added **channel-scale variation**, not a claim that every route becomes more sinuous. The fixed steep cohort has median sinuosity 1.0; only three of 72 receive local bends, allowing gentle subreaches without a global ravine-sinuosity target.

| Seed | Reaches with authored bends / total | Authored bend lobes | Maximum amplitude per reach P50 / P90 (m) | Channel/valley length ratio P90 |
| --- | ---: | ---: | ---: | ---: |
| 42 | 30 / 47 | 89 | 54.7 / 126.7 | 1.01672 |
| 71 | 33 / 48 | 88 | 67.8 / 165.8 | 1.02733 |
| 127 | 29 / 48 | 89 | 53.1 / 155.5 | 1.01596 |
| 256 | 28 / 48 | 95 | 85.7 / 162.5 | 1.02575 |
| 7 | 34 / 48 | 85 | 79.3 / 168.8 | 1.01710 |
| 19 | 26 / 47 | 83 | 54.7 / 147.8 | 1.01719 |
| 314 | 31 / 48 | 106 | 80.1 / 169.1 | 1.02579 |
| 4096 | 30 / 48 | 81 | 80.7 / 175.3 | 1.01592 |

### Preselected seed42 trunk checks

These routes were selected before the implementation, avoiding selection only for large measured gains.

| Scene / reach key | 250 m turns, baseline → final | Final authored lobes | Maximum amplitude (m) | Channel/valley length ratio |
| --- | ---: | ---: | ---: | ---: |
| north-plain / 12886208813354964480 | 3 → 7 | 6 | 87.5 | 1.01031 |
| east-inlet / 7630393472951781376 | 2 → 5 | 4 | 86.1 | 1.00402 |
| west-range / 1391454601869358336 | 2 → 8 | 3 | 84.9 | 1.00139 |

The ordinary preselected trunks now have 84.9–87.5 m local amplitudes, while their broad valleys remain independently routed and graded. The west-range reach's overall sinuosity rise (1.024→1.117) comes mainly from its changed coarse valley, whose final sinuosity is 1.115; local channel bending adds only about 0.14% length there. The north-plain and east-inlet add about 1.03% and 0.40% beyond their valley lengths. This separation prevents attributing a changed broad corridor entirely to new channel meanders.

Measured verdict: the final candidate adds smaller-scale channel variation selectively, preserves steep-route controls, and passes the bounded planning, grading independence and actual wet-bed probes. The [matched visual review](meanders-visual-review.md) records modest ordinary curvature gains and the remaining regular corridors, while identifying the deliberately selected stronger case separately. Geometry statistics alone do not establish exploration quality.

Timing results are reported separately in the [validation and cost summary](README.md#cost-and-scope-limits). The existing diagnostic payload estimate includes valley-path/profile/reference allocations and authored bend records, avoiding hidden planning data behind unchanged reach counts.
