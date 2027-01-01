# Discovery quarter benchmark

From the repository root in the Nix shell, run `bash profiling/urbanization/world-bench/discovery.sh /tmp/quarters-1` with a fresh output path on a 1920×1080 display. Keep the game in the foreground. The script runs four separate stationary processes and four controller processes. For an individual capture, set `MAYBRAID_HCSG_QUARTER` to `suns`, `iron`, `exchange` or `palm` in the quarters example. Without it the original previews remain available.

Each process reserves a single seed-73 authored site in Richmond at (21642, 20784). The terrain pad is at −423 m, or −421 m for Palm Court. The street is 12 cm higher to prevent terrain from showing through the paving. This controls terrain and population across revisions. It bypasses the random parcel draw and hydro test. Production Mixed Age and Modern cities instead select quarters on procedural parcels and reject wet or undersized sites. The example waits for a matching resident HCSG site. Only the view list comes from the preview.

The four stationary passes are exterior, street, interior and exterior again. Each discards 90 frames and retains 180. The controller uses the existing motor probe, with a 240-frame settle and a return leg. The simulation clock advances 1/60 s per update. CSV intervals use wall time. Report the two modes separately because the controller tends to pace near 60 Hz. Screenshots use separate processes.

Street collision covers structural blocks, batters and cylindrical supports close to grade. Upper rooms still stream as visual detail. This suite does not certify upper-floor traversal, city density, offscreen actor support, or performance while crossing multiple districts. One pass per case gives directional evidence only.

## Street residents

Compare the same fixture on [the world integration](https://github.com/ramate-io/maybraid/pull/1780) and the resident branch. Only the walk enables the active play session. Stationary views measure the presentation workload. Each development offers up to five floor-supported local places along a public street. Districts with at least four suitable points try to admit two civilians, a guard and a visitor. Seed 73 selects a raider at Iron Hall and Saffron Exchange, and a brawler elsewhere. The controller probe drives a motor without providing a full combat player.

The resident branch also produces `residents.csv`. Every 120 updates the example samples bound bodies. The admission check includes settling and requires an observation of all four bodies together near street height with no physics support hold. The reported range uses samples from the first scored interval onward. An encounter can reduce the live count before that interval. The movement column counts bodies displaced more than 0.5 m horizontally from their first observed position. It does not establish that an actor reached a destination or exercised any particular combat reaction.

## M4 Pro comparison

[Per-case CSV](discovery-m4-pro.csv) includes the world integration (`world`), the first resident pass with mobile civilian homes (`roaming`) and the final version with fixed homes (`residents`). The four cases are pooled by frame within each mode. Memory is the highest observed macOS process footprint across those cases, including startup. Frame percentiles use nearest rank.

| Build | Mode | Frames | FPS | p50 ms | p95 ms | p99 ms | Worst ms | >33 ms | Peak MiB |
|---|---|---:|---:|---:|---:|---:|---:|---:|---:|
| World | Stills | 2880 | 60.01 | 16.68 | 17.76 | 18.45 | 20.71 | 0 | 2413 |
| Residents | Stills | 2880 | 60.01 | 16.66 | 17.79 | 18.65 | 22.50 | 0 | 2476 |
| World | Walks | 4552 | 59.99 | 16.66 | 17.70 | 18.62 | 26.98 | 0 | 2386 |
| Residents | Walks | 4504 | 59.96 | 16.66 | 17.81 | 19.14 | 48.98 | 2 | 2492 |

All walks completed both legs with every measured controller sample grounded. All four sites admitted the four bodies at street height. During the final walks the sampled live count ranged from two to four at Iron Hall and three to four at Saffron Exchange. Both other sites held four. Peak counts displaced by over half a meter were three at Two Suns and Iron Hall and four at Exchange and Palm Court. No scored observation had a pending support hold.

Two Suns had consecutive 33.47 and 48.98 ms frames on the return leg. The earlier roaming build had a 124.26 ms spike at Iron Hall that did not recur on the final walk. Trace those encounters before claiming hitch-free play. Immediate presentation still clustered near 60 Hz, so these timings cannot establish uncapped GPU headroom. Same-seed runs can differ in encounter order and length. Saffron Exchange covered 75.57 m in 1255 frames with residents and 75.44 m in 1303 frames without them.
