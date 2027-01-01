# Discovery quarter benchmark

From the repository root in the Nix shell, run `bash profiling/urbanization/world-bench/discovery.sh /tmp/quarters-1` with a fresh output path on a 1920×1080 display. Keep the game in the foreground. The script runs four separate stationary processes and four controller processes. For an individual capture, set `MAYBRAID_HCSG_QUARTER` to `suns`, `iron`, `exchange` or `palm` in the quarters example. Without it the original previews remain available.

Each process reserves a single seed-73 authored site in Richmond at (21642, 20784). The terrain pad is at −423 m, or −421 m for Palm Court. The street is 12 cm higher to prevent terrain from showing through the paving. This controls terrain and population across revisions. It bypasses the random parcel draw and hydro test. Production Mixed Age and Modern cities instead select quarters on procedural parcels and reject wet or undersized sites. The example waits for a matching resident HCSG site. Only the view list comes from the preview.

The four stationary passes are exterior, street, interior and exterior again. Each discards 90 frames and retains 180. The controller uses the existing motor probe, with a 240-frame settle and a return leg. The simulation clock advances 1/60 s per update. CSV intervals use wall time. Report the two modes separately because the controller tends to pace near 60 Hz. Screenshots use separate processes.

Street collision covers structural blocks, batters and cylindrical supports close to grade. Upper rooms still stream as visual detail. This suite does not certify upper-floor traversal, city density, offscreen actor support, or performance while crossing multiple districts. One pass per case gives directional evidence only.
