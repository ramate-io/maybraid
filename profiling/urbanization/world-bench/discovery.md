# Discovery quarter benchmark

## Natural townships

The [controller walk](../../../maybraid/agent/scripts/discovery-districts.jsonl) follows 17 waypoints over 2.25 km in Discovery. It starts south of Raincourt, passes Dusk Chime and Saffron Exchange and returns to Iron Hall. The game chooses parcels, pads, residents and water exclusions normally. Use a native release build with Tracy, an isolated save directory and a matching collector on PATH. Keep the game in the foreground.

```sh
unset MAYBRAID_HCSG_QUARTER MAYBRAID_QUARTER_REFERENCE MAYBRAID_QUARTER_AUDIT
export MAYBRAID_RESOLUTION=1920x1080 MAYBRAID_FULLSCREEN=1 MAYBRAID_VSYNC=off
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
export MAYBRAID_SKY_PHASE=0.56 MAYBRAID_AGENT_EXCLUSIVE=1 MAYBRAID_AGENT_DIAGNOSTICS=1
export MAYBRAID_DISTRICT_LOG=1 MAYBRAID_FLIGHT_TIMEOUT=600 RUST_LOG=info
export MAYBRAID_SAVES="$(mktemp -d)"
bash profiling/tracy-flight.sh discovery-districts townships 1
```

The script raises player health once to survive combat and pauses diagnostic events before timing. Score consecutive Tracy update starts inside the scenario marks. Verify that every waypoint reports arrival. Use `DISTRICT` lines to check the actual live layouts, seeds and GPU status. Revisiting a retired district can produce another admission for the same site.

### Results on Apple M4 Pro at [3b8eafe4e](https://github.com/ramate-io/maybraid/commit/3b8eafe4e)

One native Metal walk with a 15 s warmup reached 17/17 waypoints. Sampled horizontal travel was 2,236 m. All 843 foreground samples during measurement were fullscreen. Screenshots were outside the timing marks. The seven distinct GPU sites were three Raincourts, two Dusk Chimes, Saffron Exchange and Iron Hall. One site loaded twice. Live physics bodies ranged from 51 to 104. Peak physical footprint including startup was 3,879 MiB.

| 17,300 intervals | FPS | p50 ms | p95 ms | p99 ms | Max ms | >33 ms | >50 ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| Controller walk | 79.58 | 12.77 | 17.96 | 20.28 | 400.01 | 10 | 1 |

Main App p95 was 11.80 ms, physics 1.07 ms, extraction 1.04 ms and Render App 17.03 ms including a 6.80 ms p95 window preparation span. These wall times overlap. Seven measured district admissions took 2.17–7.73 ms. None of their frames exceeded 19 ms.

At 47.96 s near (8948, −6473), Bevy spent 387.23 ms in `process_pipeline_queue_system`. Dusk Chime loaded in 7.16 ms the preceding frame. The trace identifies the queue but does not identify the pipeline variant. Record the queued keys on a cold replay before extending [material warmup](../../../maybraid/world/lib/src/pipeline_warmup.rs). A second queue stall took 38.65 ms. Three consecutive early hitches had 38.57–43.60 ms Main App spans. The five remaining hitches included 21.39–25.10 ms in `prepare_windows`. The log also flagged weather swirl visibility throughout play. During warmup a clothing material command targeted an entity that had already despawned.

A separate survey using the default terrain and watershed settings found 1,306 district sites across 625 cells (indices −12 through 12 on each axis). A fullscreen camera pass checked one real site per design against its coordinates, seed and GPU admission. Only four designs were on the timed route. To visit the multi-site modern neighborhood, start at (1794, −6078) for Loom Gate, then head toward (1722, −5411) for Palm Court. The internal names `OldCity` and `Sanctuary` refer to Dusk Chime and Court of the Two Suns.

## Natural stair and street checks

Use the settings above and a fresh save for each route. The scripts raise health, keep combat active and use the player motor. Optional screenshots taken in validation runs are omitted from the scripts.

| Script | Expected travel |
|---|---|
| [discovery-palm-stairs](../../../maybraid/agent/scripts/discovery-palm-stairs.jsonl) | Enter from the gallery on level 2. Climb two flights through eight waypoints. Player Y rises from 403.28 to 410.88 m. |
| [discovery-iron-stairs](../../../maybraid/agent/scripts/discovery-iron-stairs.jsonl) | Climb from 471.64 to 475.42 m, cross the bridge, then descend to 471.64 m in three waypoints. |

Check every waypoint and the player samples for height, grounding and pending support. XZ arrival alone can also succeed on the floor below. For street residents, group `STREET` log lines by district root and lane. Each reports grounded arrival within 46 cm horizontally and 50 cm vertically of a registered place. Verify successive distinct destinations, excluding the initial spawn stop. Wide routes loop down both sides of the street. Single lanes reverse at either end. Combat, evasion and downed states interrupt the walk.

## Four controlled sites

From the repository root in the Nix shell, run `bash profiling/urbanization/world-bench/discovery.sh /tmp/quarters-1` with a fresh output path on a 1920×1080 display. Keep the game in the foreground. The script runs four separate stationary processes and four controller processes. For an individual capture, set `MAYBRAID_HCSG_QUARTER` to `suns`, `iron`, `exchange` or `palm` in the quarters example. Without it the original previews remain available.

Each process reserves a single seed-73 authored site in Richmond at (21642, 20784). The terrain pad is at −423 m, or −421 m for Palm Court. The street is 12 cm higher to prevent terrain from showing through the paving. This controls terrain and population across revisions. It bypasses the random parcel draw and hydro test. Discovery uses the full 14-design catalog across six settlement recipes and rejects wet or undersized sites. The original building kits remain available for authored sites and standalone lattice tests. The example waits for a matching resident HCSG site. Only the view list comes from the preview.

The four stationary passes are exterior, street, interior and exterior again. Each discards 90 frames and retains 180. The controller uses the existing motor probe, with a 240-frame settle and a return leg. The simulation clock advances 1/60 s per update. CSV intervals use wall time. Report the two modes separately because the controller tends to pace near 60 Hz. Screenshots use separate processes.

Structural collision follows the page that supplies the geometry, including upper plates, beams and columns. A streamed stair flight can retire independently of the exterior deck. This suite does not certify upper-floor traversal, city density, offscreen actor support, or performance while crossing multiple districts. One pass per case gives directional evidence only.

## Street residents

Only the walk enables the active play session. Stationary views measure the presentation workload. Each development offers up to five floor-supported local places along a public street. Districts with at least four suitable points try to admit two civilians, a guard and a visitor. Seed 73 selects a raider at Iron Hall and Saffron Exchange, and a brawler elsewhere. The controller probe drives a motor without providing a full combat player.

The resident branch also produces `residents.csv`. Every 120 updates the example samples bound bodies. The admission check includes settling and requires an observation of all four bodies together near street height with no physics support hold. The reported range uses samples from the first scored interval onward. An encounter can reduce the live count before that interval. The movement column counts bodies displaced more than 0.5 m horizontally from their first observed position. It does not establish that an actor reached a destination or exercised any particular combat reaction.

## Kin crowd pages

Run the control and resident passes from the same checkout in the Nix development shell. Use a fresh directory for each invocation.

```bash
MAYBRAID_QUARTER_RESIDENTS=off bash profiling/urbanization/world-bench/discovery.sh /tmp/quarters-control
MAYBRAID_QUARTER_RESIDENTS=on bash profiling/urbanization/world-bench/discovery.sh /tmp/quarters-kin
```

The control keeps the Kin renderer, local destinations, HCSG scene and background population enabled. Only the fixed benchmark site honors the resident switch. Both passes use adaptive Kin. The district's four street slots and up to three patrol slots share one render page with a dedicated lane for the visitor, two for civilians and one for the guard. The three street AI groups keep their own identities, threat responses and LOD. Close views keep the district packed. Far views can use the reduced Kin geometry. The generated mob path no longer builds a second character assembly or accepts a legacy render mode.

Every 120 updates the audit compares bound residents with Kin roots, their slot mask and the page mesh entities. Hidden slots must be downed and absent from the published mask. The checker requires a sample of all four visible street slots together for each resident case. These are ECS observations before view culling and hardware batching. Neither these counters nor the wall-clock frame timings establish a Metal draw count or the time spent in a GPU pass.

## Multi-level resident patrols

The [street build](https://github.com/ramate-io/maybraid/commit/68bc7107dd2e2eab236d6d330f8f316da607ce61) is the control for the [paired M4 Pro runs](discovery-storeys-m4-pro.csv). The candidate adds staircase and deck collision, bounded patrols and vertical filtering for NPC separation. Seed 73, native fullscreen 1920×1080, Native styling, Low shadows, proxy canopy, VSync off. Build order alternated by development. Each site ran one four-view still sequence and one out-and-back street walk per build. Paired results exclude warmup, observer runs and screenshots.

| Build | Case | Frames | FPS | p50 ms | p95 ms | p99 ms | Worst ms | >33 ms | Peak MiB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Street | Stills | 2880 | 123.82 | 7.88 | 11.14 | 14.85 | 23.73 | 0 | 2831 |
| Multi-level | Stills | 2880 | 126.23 | 7.58 | 11.16 | 14.67 | 27.84 | 0 | 2821 |
| Street | Walks | 4520 | 119.27 | 8.29 | 10.66 | 12.15 | 19.14 | 0 | 2805 |
| Multi-level | Walks | 4515 | 123.47 | 7.88 | 10.60 | 12.64 | 24.65 | 0 | 2782 |

All walks completed with every scored controller sample grounded. The multi-level build had 87 ownership observations, 82 populated. Each populated sample had one shared mesh, with zero legacy or duplicate residents. No scored population sample had a pending support hold. The CSV uses `scored-hitch4` for the street build and `scored-levels3` for the candidate.

Treat this as directional. Iron Hall accounts for the average FPS gain. All three other walks were within 1% of the control. The p99 rose by 0.49 ms and the worst interval rose by 5.51 ms. Saffron Exchange reached seven residents with frequent changes of shop pages. The Two Suns street walk remained outside the drum activation radius. The separate `scored-upper` camera pass covered all four sites with active upper patrols. Across 4524 frames it measured 136.49 FPS, 9.31 ms p95 and 12.11 ms p99. Two Suns sample 289 took 84.80 ms, the sole interval above 33 ms. The queue diagnostic repeat peaked at 14.83 ms with no logged queue activity during scoring. A normal repeat peaked at 14.37 ms. The original hitch remains unexplained.

### What the routes cover

Up to three additional residents use lanes 4–6 of the existing district Kin page. One patrol travels between two adjacent floors. The admission radius is 26 m from the upper floor origin, with retention to 34 m. The two room pages must both be present for a streamed route. Retiring either page removes that patrol. Iron Hall and the Two Suns drums have fixed structure in the district shell. Palm Court and Exchange load floor detail on demand. The stairs use continuous physical slopes. Tactical responses can interrupt a patrol.

This is local circulation. A resident does not plan arbitrary trips across an entire tower. The upper collision covers stair flights, landings and supporting decks. The fixture does not certify every wall, furnishing, balcony or a player climb to the roof.

### Reproduce the separate route checks

Run the same optimized example with a fixed upper camera and the normal controller below. These are functional probes. Keep them out of the matched timing set. Use the environment from `discovery.sh` with residents enabled.

```bash
export MAYBRAID_CROWD=adaptive MAYBRAID_QUARTER_RESIDENTS=on
export MAYBRAID_FULLSCREEN=1 MAYBRAID_RESOLUTION=1920x1080 MAYBRAID_VISUAL_STYLE=native
export MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy MAYBRAID_VSYNC=off MAYBRAID_SKY_PHASE=0.56
out=$(mktemp -d)
bin=${CARGO_TARGET_DIR:-target}/perf/examples/quarters
for spec in 'palm palm-stop palm-observatory' 'exchange lane saffron-home' 'suns sun-cross sun-bridge' 'iron iron-nave iron-bridge'; do
  read -r kind walk eye <<< "$spec"
  MAYBRAID_HCSG_QUARTER="$kind" MAYBRAID_QUARTER_ROUTE="$walk" MAYBRAID_QUARTER_OBSERVE="$eye" \
    "$bin" "$out/$kind-walk" 73 "$walk" > "$out/$kind-walk.log" 2>&1
done
MAYBRAID_HCSG_QUARTER=iron MAYBRAID_QUARTER_ROUTE=iron-nave MAYBRAID_QUARTER_OBSERVE=iron-bridge \
  "$bin" "$out/quiet-walk" 72 iron-nave > "$out/quiet-walk.log" 2>&1
python3 profiling/urbanization/world-bench/discovery-patrol.py "$out"
```

[Arrival records](discovery-storeys-patrol.csv) count grounded upper → lower → upper sequences per host. A lone U means the host reached its spawn landing only. The level index is zero-based and names the lower endpoint. The measured rise includes initial spawn clearance of up to 15 cm. In the fixed observer runs, three residents each completed two round trips at Palm Court and Exchange. Three completed one each in the Two Suns drums. The Iron Hall guard spawned above the street but did not complete a patrol during the seed 73 encounter. The same bridge check on seed 72 completed two round trips. Startup camera changes can retire a host before it walks.

## Native M4 Pro results with the Kin stack

[Per-case timings](discovery-kin-m4-pro.csv) and [ownership samples](discovery-kin-ownership.csv) cover all four sites. The same optimized executable ran the control (`kin-off`, district residents disabled) and candidate (`kin-on`, district residents added) sequentially. Both use the [#1778](https://github.com/ramate-io/maybraid/pull/1778) stack. Pooled percentiles use nearest rank. FPS is the number of samples divided by elapsed wall time. Peak memory is the highest observed macOS process footprint across cases, including startup.

| Configuration | Frames | FPS | p50 ms | p95 ms | p99 ms | Worst ms | >33 ms | Peak MiB |
|---|---:|---:|---:|---:|---:|---:|---:|---:|
| Stills, control | 2880 | 128.37 | 7.49 | 11.00 | 14.29 | 18.98 | 0 | 2831 |
| Stills, Kin | 2880 | 127.27 | 7.47 | 11.12 | 14.80 | 23.01 | 0 | 2815 |
| Walks, control | 4552 | 126.34 | 7.75 | 10.20 | 12.32 | 24.04 | 0 | 2732 |
| Walks, Kin | 4552 | 120.22 | 8.00 | 11.23 | 16.84 | 42.36 | 3 | 2757 |

All eight walks completed both legs and every scored controller sample was grounded. Across 86 ownership samples, 81 had a populated district page and every populated page had one mesh entity. All four lanes were visible together in 64 samples. The five empty samples were distant Two Suns views. Seven samples included a hidden downed character. The published masks matched the visible slots throughout sampling, with zero legacy or duplicate resident headings. Residents moved at all four sites. One Iron Hall sample included a body waiting for support. It cleared by the next sample. No exhausted support search was logged.

Terrain residency varied during early exterior views. Restricting the still comparison to street and interior passes gave 143.72 versus 140.51 FPS and 8.68 versus 8.84 ms p95. Return legs alone gave 121.95 versus 119.34 FPS and 10.23 versus 10.59 ms p95. The earlier build clustered near 60 Hz, so comparing FPS across revisions would confound pacing and content changes.

The largest walking p95 increase was at Iron Hall, from 9.23 to 16.61 ms. All three frames above 33 ms clustered at the reversal, at samples 594 and 597 in Iron Hall and 681 in Exchange. A separate diagnostic pass with `MAYBRAID_QUARTER_PIPELINES=1` reproduced Iron Hall sample 597 at 40.16 ms. The synchronous queue took 22.99 ms within that frame to process two standard PBR variants, one prepass and one opaque, with UVs and vertex colors. Those descriptors use Bevy's shaders. The queue evidence explains part of the spike but does not establish the cause of the wider p95 increase. Exchange peaked at 19.21 ms on the diagnostic pass. The follow-up below tests a shared mesh layout.

## Loot and turn hitches on macOS

The [original Kin build](https://github.com/ramate-io/maybraid/commit/61ce2aeccb8ccf854758283ffac46be1db576721) queued a painted PBR mesh with both vertex colors and UVs during encounters. A second diagnostic at Saffron Exchange caught a 34.37 ms frame, including 26.01 ms of synchronous work for opaque, depth and directional shadow pipelines. A dropped satchel inherits UVs from its component primitives but uses vertex paint alone. Removing that unused attribute lets it use the common painted layout. This saves eight bytes per vertex and avoids adding a startup warmup. Geometry, character count, AI and shadow settings are unchanged.

[Per-walk measurements](discovery-loot-m4-pro.csv) use the same M4 Pro fixture and settings above. Iron Hall and Exchange ran twice per build in before/after then after/before order, using separate processes with pipeline logging off. The turn window spans ten samples either side of the first return sample. Encounters vary, even at seed 73. Durations are pooled by frame.

| Walks | Frames | FPS | p50 ms | p95 ms | p99 ms | Worst ms | >33 ms |
|---|---:|---:|---:|---:|---:|---:|---:|
| Iron Hall + Exchange, original | 4887 | 117.84 | 8.42 | 10.57 | 12.83 | 40.64 | 2 |
| Iron Hall + Exchange, shared layout | 4946 | 125.78 | 7.71 | 10.33 | 12.49 | 44.79 | 1 |
| Four sites, shared layout | 4514 | 123.31 | 8.02 | 10.44 | 12.24 | 19.56 | 0 |

The four-site row includes the first optimized pair and one walk each at Two Suns and Palm Court. All 120 sampled Kin masks across the ten walks matched the bound and visible residents, with zero legacy or duplicate ownership. All walks completed fully grounded with no fullscreen gaps.

The worst turn window fell from 40.64 to 19.56 ms. The second optimized Iron Hall walk had a separate 44.79 ms interval at sample 482, before the return leg at 596. It remains unattributed. In [separate queue diagnostics](discovery-loot-queues.csv), neither Iron Hall repeat reached 30 ms. Both reported a visible drop. Neither Exchange repeat reported one. None of the four optimized probes queued a painted UV variant during the walk. Set `MAYBRAID_QUARTER_PIPELINES=1` on the example directly to reproduce. The first two run names in the queue CSV are original builds without the drop marker. Empty queue times mean no new pipelines or drains over 1 ms were logged. The marker includes shadow visibility.

This measures the hitches in the fixture. Encounter timing, presentation pacing and other first-use effects still vary. The results do not establish a sustained throughput improvement or cover a full combat session across districts.

## Historical M4 Pro comparison before Kin integration

This earlier run used the old character models at [484447240](https://github.com/ramate-io/maybraid/commit/4844472404262e0d9c30e9a263b0ed7d3440520a). The [per-case CSV](discovery-m4-pro.csv) includes the world integration (`world`), the first resident pass with mobile civilian homes (`roaming`) and the final version with fixed homes (`residents`). The four cases are pooled by frame within each mode. Memory is the highest observed macOS process footprint across those cases, including startup. Frame percentiles use nearest rank.

| Build | Mode | Frames | FPS | p50 ms | p95 ms | p99 ms | Worst ms | >33 ms | Peak MiB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| World | Stills | 2880 | 60.01 | 16.68 | 17.76 | 18.45 | 20.71 | 0 | 2413 |
| Residents | Stills | 2880 | 60.01 | 16.66 | 17.79 | 18.65 | 22.50 | 0 | 2476 |
| World | Walks | 4552 | 59.99 | 16.66 | 17.70 | 18.62 | 26.98 | 0 | 2386 |
| Residents | Walks | 4504 | 59.96 | 16.66 | 17.81 | 19.14 | 48.98 | 2 | 2492 |

All walks completed both legs with every measured controller sample grounded. All four sites admitted the four bodies at street height. During the final walks the sampled live count ranged from two to four at Iron Hall and three to four at Saffron Exchange. Both other sites held four. Peak counts displaced by over half a meter were three at Two Suns and Iron Hall and four at Exchange and Palm Court. No scored observation had a pending support hold.

Two Suns had consecutive 33.47 and 48.98 ms frames on the return leg. The earlier roaming build had a 124.26 ms spike at Iron Hall that did not recur on the final walk. Trace those encounters before claiming hitch-free play. Immediate presentation still clustered near 60 Hz, so these timings cannot establish uncapped GPU headroom. Same-seed runs can differ in encounter order and length. Saffron Exchange covered 75.57 m in 1255 frames with residents and 75.44 m in 1303 frames without them.
