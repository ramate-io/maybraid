# Recovering terrain character after PR #1700

The user reviewed the PR #1700 renders and found that the spire repair had gone too far: broad smooth ramps replaced much of the sharp ridge and small-feature character. The earlier acceptance focused too strongly on reduced P95 slope. This revision judges retained variation and interesting routes as well as avoiding the original altitude-amplified needle carpet.

## Diagnosis and bounded candidate

The regional range still had broad shoulders, but no narrow summit profile. Jersey then applied the same short-edge × 0.055 displacement limit, 25% edge fade and character attenuation to every family. A small ravine and a rolling-ground ripple received the same policy. In quiet terrain, interpolated occupancy noise clustered near 0.5 while the acceptance threshold could be below 0.1; configured sparse occupancy became zero actual leaves. Any surviving small stamp also received the quiet-region strength reduction.

The first candidate retains the datum correction and bounded broad shoulders. It adds a sharper summit cross-section **inside the existing range envelope**, using the same nine-point spine. Relative lift is 260–340 m at peaks, 75 m at two authored notches and zero at endpoints. The half-width is seeded within roughly 700–940 m; a squared side profile has a sharp axis and a smooth, compact foot. This is not a new HCSG author or a second regional routing system.

Existing Jersey families now have explicit policies tied to their authored scale and purpose:

| Family | Displacement / leaf short edge | Maximum budget (m) | Edge ease / short edge |
| --- | ---: | ---: | ---: |
| Massif | 0.20 | 120 | 0.15 |
| Canyon | 0.22 | 160 | 0.14 |
| Plateau | 0.14 | 140 | 0.18 |
| Rolling ground | 0.08 | 30 | 0.12 |
| Pocket terrain | 0.14 | 100 | 0.18 |
| Valley | 0.18 | 150 | 0.18 |

Budgets are still modulated by existing roughness and strength. No arbitrary fraction of a huge original displacement bypasses the limiter. Small-family occupancy uses a stable uniform leaf draw modulated by the existing correlated density field, so sparse probabilities remain sparse rather than disappearing. Selected small features retain a strength floor of 0.35 times the global strength control; quietness primarily reduces their frequency. Large-family occupancy retains its existing correlated gate. No new rough-patch subsystem was introduced.

Higher noise bands recover contrast only where the existing roughness field calls for it: after the broadest octave, decay varies from 0.38 to 0.5 with local roughness. Quiet noise and broad relief remain restrained. Mesh identity includes the new crest geometry, family budgets, edge widths, small-feature strength floor and `spectrum_revision = 3`. Disabled-character generation retains the legacy path.

## Validation and sampling

The existing altitude-translation, bounded support, negative-coordinate, rebuild/order and legacy-parity regressions remain. New checks require sparse low-likelihood leaves across seeds and a sharp summit with a distinct lower crest lift and no exterior foot wall. Central validation includes Cargo and actual renderer runs. The corrected cubic crest is included in the measured candidate below.

The existing regional diagnostic now covers seeds **42, 71, 127 and 256**, with the original plain/enclave/plateau/crest domains plus spine-relative summit/pass/shoulder domains. It samples actual regional-plus-Jersey terrain, reports occupied leaves, height range, Jersey displacement and slope distributions, and adds **20 m and 80 m detrended relief**: the absolute difference from the average of four cardinal neighbors. This measures small terrain variation separately from an overall hillside. The sampled average now covers 22 height calls per sample; timing is not directly comparable with earlier diagnostic mixtures.

Capture priorities are a ridge traverse through the authored notch, its shoulder, and an actual small ravine or hill found in the seeded domain. Fixed absolute cameras and matched ground-relative cameras should be distinguished. The 10 m mesh-pitch crest views from PR #1700 cannot establish the quality of sub-20 m terrain, so close selected-feature views need a finer supported mesh setting. A lower P95 slope is not itself an acceptance target: recognizable ridges, quiet rests, rough alternatives and small discoveries should coexist.

## Status

The final coordinated suite passes 282 tests, including the corrected cubic crest and production drainage-profile simplification. The regional diagnostic, full world check and playground build also pass. The previous PR #1700 report remains historical evidence; its smooth crest render predates this balance correction. Rendered observations are recorded in the [current visual review](visual-review.md).


## Focused crest correction after candidate 4

The actual seed42 regional overview exposed a long faceted blade before drainage or Jersey composition. The sharp cross-section followed eight straight spine segments; nearest-segment projection could also choose different grades across bends. The crest now uses a single longitudinal coordinate, cubic Hermite interpolation through the same spine knots, and bounded smooth interpolation of the same relative lifts. This retains a sharp axis and zero-slope feet without segment ownership seams. Sampling remains a bounded scan of eight spans with no allocation or iterative solve. `LandformCrest` Debug includes `curve_revision = 1`, so mesh identity changes even though the authored knots remain unchanged.

A bent-spine regression checks flank height and slope continuity through a knot and checks that the crest departs from its old straight chord. The original sharp-axis, compact-foot and low-lift-notch checks remain. Final visual acceptance requires candidate5 captures; candidate4 is diagnostic evidence, not the accepted result.

The corrected candidate5 diagnostic also shows why authored low lift must not be called a guaranteed walking pass: seed127's sampled notch was 1467.9 m, while its separate sampled summit was 1300.1 m, because broad terrain and Jersey contribute to final elevation. Route descriptions must use composed terrain, not crest lift alone. 


## Candidate5 measured variation

[Raw diagnostic output](regional-balance-diagnostic5.txt) samples 1,024 points in each 2 km domain. Values below include regional terrain and actual Jersey composition, not downstream basin/river/lake grading. Crest rows use the fixed comparison center (10,240, 20,480), so they are not selected local maxima. Relief is the sampled maximum minus minimum; detail is P95 detrended relief at the indicated neighbor radius; slope is rise/run. Occupancy counts generated family leaves, not independently visible discoveries.

| Seed | Domain | Relief (m) | Detail 20 / 80 m (m) | Occupied leaves | P95 slope |
| --- | --- | ---: | ---: | ---: | ---: |
| 42 | enclave | 330.7 | 5.65 / 29.98 | 66 | 1.54 |
| 42 | crest | 457.9 | 3.69 / 26.71 | 75 | 1.08 |
| 71 | enclave | 353.1 | 4.57 / 35.33 | 90 | 1.66 |
| 71 | crest | 520.5 | 3.02 / 18.87 | 76 | 1.14 |
| 127 | enclave | 315.9 | 4.76 / 31.89 | 73 | 1.22 |
| 127 | crest | 519.5 | 2.68 / 16.59 | 75 | 1.10 |
| 256 | enclave | 328.4 | 5.13 / 29.98 | 80 | 1.39 |
| 256 | crest | 880.9 | 4.72 / 27.02 | 55 | 1.43 |

Quiet areas remain distinct: plain relief is 16.9–31.0 m and plateau relief is 18.7–28.9 m across these seeds, versus crest relief of 457.9–880.9 m and enclave relief of 315.9–353.1 m. Plain/plateau occupied-leaf counts are respectively 9/8 (42), 9/3 (71), 8/11 (127), and 10/11 (256). Their P95 20 m detail remains 0.10–0.34 m on plains and 0.01–0.20 m on plateau interiors; the rough enclaves retain 4.57–5.65 m at that radius. This supports retained small relief and sparse quiet-area features without making every domain equally rough. It does not by itself establish compelling exploration or readable hydrological features.

For seed42, the fixed crest domain now spans 457.9 m with P95 slope 1.080, compared with PR #1700's 325.5 m and 0.686 and the original altitude-amplified version's 1499.5 m and 6.014. The goal is recovered deliberate structure rather than minimizing slope. Seed256 is a useful contrasting case: crest relief is 880.9 m, P95 slope 1.425 and maximum sampled slope 3.744. Steep local terrain remains and needs actual close-view inspection; these samples are not a global maximum or a guarantee against all isolated artifacts.

Diagnostic timings ran concurrently with capture work. They are retained only in the raw log for reproducibility and are not performance benchmarks. Actual composed-world probes now retain the seed-256 summit at 1375.2 m and shoulder at 662.4 m after the rising-valley-shoulder correction, matching the regional/Jersey diagnostic. Published #1700 had reduced those locations to −294.5 m and −225.8 m. The [visual review](visual-review.md) records rendered appearance; statistics alone do not establish exploration quality.
