# Painted crowns in Discovery

Compare with [the previous views](../README.md) at the same world coordinates.
The three noon captures matched global camera translation, rotation and
projection in the agent snapshots. Wind and terrain streaming vary. Visible
gaps behind the valley and the sky disc in the elevated view make the distant
background unreliable for pixel comparisons.

The replay follows the [area capture instructions](../README.md) with
`--start-at=1746.8,1037.9`. These are unedited Sharp 960 × 540 frames with
High shadows and proxy canopy casting. The Linux software Vulkan capture
build used an 80 ms scene spawn budget and logged physics and render counters.

At generation 1523 the inventory contained 1,387 grove catalogs and 64,264
plants, with 436,366 branch and 303,140 foliage descriptors. The previous
capture logged 430,538 branches and 299,475 foliage descriptors at the same
grove and plant counts. The new distant silhouettes spend more records on
forks, tiers and supports. The player had 15 resident tree bodies and 143
capsules at the stand. These counts do not measure frame cost.

For a hardware comparison, use the unmodified release binary at both revisions.
Run the same route with identical Low shadows and camera yaw. Record opaque
vertex and fragment time, shadow and selection time, frame tails, physics
step times and collider counts. Separate loading, traversal and a stationary
forest checkpoint. Use the [physics checks](../../../../chico/GROVE_PHYSICS.md)
to test motion, retirement and return.
