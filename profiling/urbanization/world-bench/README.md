# Four developments on world terrain

[Run the benchmark](#run-the-benchmark) · [Check the routes](#check-the-routes) · [Read the numbers](#read-the-numbers)

These are the four existing quarters on their surveyed sites in the playground. The left column uses earlier captures. The right column and the interior studies below use seed 73 with the GPU district catalog. Click a frame to inspect it at full size. Lighting and shadow settings differ across earlier studies.

| Earlier | Current |
| --- | --- |
| [![Palm Court, looking past the sails](../palm-court/avenue-drape.webp)](../palm-court/avenue-drape.webp) | [![Palm Court, occupied towers on the avenue](avenue.webp)](avenue.webp) |
| [![Iron Hall, original nave](../final/frames/nave.webp)](../final/frames/nave.webp) | [![Iron Hall, crossing above the stalls](iron-nave.webp)](iron-nave.webp) |
| [![Saffron Exchange, sleeping room](../saffron-exchange/views/saffron-home.webp)](../saffron-exchange/views/saffron-home.webp) | [![Saffron Exchange, tea room on the same lot](saffron-home.webp)](saffron-home.webp) |
| [![Two Suns, closed flank walls](../two-suns/streets/73-cross.webp)](../two-suns/streets/73-cross.webp) | [![Two Suns, openings along the cross street](sun-cross.webp)](sun-cross.webp) |

## Palm Court

The sails still meet the two anchor buildings and the collector still marks the head of the [palm walk](palm-stop.webp). The seed moves the side houses, changes how they face the boulevard and opens wider gaps at different points in the outer rows. All 20 towers have floors. The narrow fan towers have their own deck and stair opening. The [Loom Gate floor catalog](../loom-gate/README.md) supplies the room selection machinery.

| Approach | Upstairs |
| --- | --- |
| [![Wind tower entrance](palm-fan-door.webp)](palm-fan-door.webp) | [![Upper observatory](palm-observatory.webp)](palm-observatory.webp) |

## Iron Hall

The trusses set a five-metre rhythm. The hall runs for seven, nine or eleven bays. Two opposed stairs meet on a suspended bridge between the dispatch office and dining room. Freight can cross at grade away from the stairs, and the [covered loading court](iron-loading.webp) can switch sides. [Overhang](../overhang/README.md) remains a separate development.

| Crossing | Dispatch |
| --- | --- |
| [![Bridge and rails over the stalls](iron-bridge.webp)](iron-bridge.webp) | [![Dispatch room overlooking the hall](iron-office.webp)](iron-office.webp) |

## Saffron Exchange

Look for two additional rear passages and changes in the lane widths in the [market plan](saffron-plan.webp). When a work yard moves between the vault exits, both routes continue through shops. The upper floors rotate through seven arrangements, including screened beds, a cutting room and a flask bench. The two main crossings and the existing gate and road variants remain. [Earlier street survey](../saffron-exchange/Streets.md)

| Through shop | Screened sleeping alcove |
| --- | --- |
| [![Through shop with yard beyond](through-shop.webp)](through-shop.webp) | [![Cedar screen and beds](saffron-loft.webp)](saffron-loft.webp) |

## Court of the Two Suns

The [street layout and both crowns](../two-suns/README.md) carry forward. Stone sills and copper blades frame openings cut into the side and rear walls. Look for the low bench windows and the higher windows that admit light above the beds. Narrow houses can have a screened return or a rear room. Broad lots can turn sideways into a sleeping wing. The [garden wall](sun-garden.webp) screens the basin but lets the tree show from the street.

| Inside a house | Lateral wing |
| --- | --- |
| [![House and work area](sun-room.webp)](sun-room.webp) | [![Side room on a wider lot](sun-wing.webp)](sun-wing.webp) |

## Run the benchmark

Run from the repository root on the target machine with a visible, unobstructed window.

```bash
profiling/urbanization/world-bench/run.sh /tmp/quarters-baseline
```

The [runner](run.sh) launches one process per seed (7, 17 and 73 by default) using the perf profile. It requests native rendering, low shadows, proxy canopy shadows, sky phase 0.56 and vsync off. Record GPU, driver, display scale and power mode alongside the output. Repeat in a new directory after changes. Keep the same hardware, viewport, seeds, renderer and presentation mode. Allow a priming run if shader caches are cold.

For a quick check of the pipeline on one seed, use the development build.

```bash
PROFILE=dev WARMUP=3 SAMPLES=4 profiling/urbanization/world-bench/run.sh /tmp/quarters-smoke 17
```

The [camera sequence](../../../maybraid/world/playground/examples/quarters/benchmark.rs) visits an overview, a street or nave, an interior, then the original overview. Each pose gets 60 settling frames and 240 measured intervals by default. The benchmark requires the GPU catalog, skips screenshots and writes a CSV after all 16 passes. The [report](report.py) checks completeness, stable counts, both paged interiors and the return to each initial overview. It prints median and 95th percentile frame intervals per pose. Keep the return passes separate to spot terrain streaming or cache effects.

## Read the numbers

`frame_ms` measures elapsed wall time between updates with a monotonic clock. The normal playground timing overlay uses a fixed simulation step and can print 60 fps throughout. These intervals include presentation and world work. Use a GPU trace to attribute rendering cost. The CSV also records physical viewport size and the number of meshed terrain tiles, which may change as the world streams.

`parts`, `lamps` and `pages` are resident district catalog entries before visibility selection. `floors` counts individually loaded floor pages. Iron Hall and Two Suns use the static district with distance-selected detail, so zero floor pages there is expected. These counters exclude terrain, trees, GPU allocations and unrelated ECS entities.

### Seed 73 residency

A short development run on a software Vulkan adapter exercised all four placements. Use these counts to check the workload. Timings from that machine would be misleading for a player GPU.

| Site | Overview parts | Street parts | Interior parts | Return parts | Loaded floors in order |
| --- | ---: | ---: | ---: | ---: | --- |
| Iron Hall | 4,602 | 4,602 | 4,602 | 4,602 | 0 → 0 → 0 → 0 |
| Saffron Exchange | 4,433 | 4,908 | 4,792 | 4,433 | 0 → 8 → 8 → 0 |
| Court of the Two Suns | 18,127 | 18,127 | 18,127 | 18,127 | 0 → 0 → 0 → 0 |
| Palm Court | 2,460 | 3,426 | 3,385 | 2,460 | 0 → 7 → 8 → 0 |

Start hardware profiling with Two Suns. Compare its street and overview while tracking indirect draws, shadow cost and memory. If the resident set is the constraint, the natural first split is one page per workshop interior. If render time dominates, measure the roof and facade batches before changing the catalog.

The two paged sites generate detail from a building record and floor index. Palm Court admits detail within 24 m and retains it to 28 m. Saffron uses 18 m and 22 m. Both keep at most eight floors loaded. On this seed the CPU plan and reserved records occupy 648 bytes for Palm Court and 960 bytes for Saffron. Fully expanding every floor would produce 24,813 parts in Palm Court and 8,930 in Saffron. Each site stays within the 256 KiB test budget for the shell and the eight largest floor payloads, including their lamps. This accounting excludes the plans, allocation overhead, mesh data, materials, GPU buffers and ECS bookkeeping.

### Variation between seeds

The CPU sweep generated all four sites for each of 512 seeds, selected floors in camera order and counted shell plus selected detail parts. All 2,048 sites had their required views, and all returned to zero selected floors. These are ranges for the sampled poses. A different route through the same buildings can select a different set of rooms.

| Site | Overview parts | Street parts | Interior parts |
| --- | ---: | ---: | ---: |
| Iron Hall | 2,763–4,615 | 2,763–4,615 | 2,763–4,615 |
| Saffron Exchange | 4,266–4,563 | 4,737–5,066 | 4,657–5,038 |
| Court of the Two Suns | 15,357–18,938 | 15,357–18,938 | 15,357–18,938 |
| Palm Court | 2,323–2,550 | 2,438–3,569 | 3,057–3,419 |

## Check the routes

| Site | Coverage | Result |
| --- | --- | --- |
| Palm Court | 512 seeds, 20 towers each | 84,355 occupied floors, 143–184 per site. Entrance, stair treads, landings and room access checked in tower coordinates. |
| Iron Hall | 60 distinct structural combinations among 512 seeds | Main and side aisles, loading access, both stair flights up and down, bridge and upper rooms. |
| Saffron Exchange | 512 seeds | 41,451 floors, 70–95 per site. Street connectivity, doors, counters, stairs and roof crossings. |
| Court of the Two Suns | 512 seeds alternating crowns | 11,635 homes, 19–27 per site. Both directions through each layout, with separate landmark walks for both crowns. |

```bash
cargo test --locked -p urbanization-developments --lib
cargo test --locked -p maybraid-world-playground --example quarters
cargo test --locked -p maybraid-world-playground --example quarters benchmark_corpus -- --ignored --nocapture
for test in boulevard_corpus exchange_corpus settlement_corpus; do
    cargo test --locked -p urbanization-developments --lib "$test" -- --ignored --nocapture
done
```

The probes use generated geometry. They cannot certify collision with the production player controller. Each benchmark loads one quarter at a time on the playground terrain. Production placement, adjacent districts, controller traversal and continuous camera motion during streaming still need a separate world test.
