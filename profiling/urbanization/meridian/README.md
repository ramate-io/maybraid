# Meridian · The ochre vault

**[Current review · Enter the marble wings, visit the outdoor amphitheatre and compare the hangar](Works.md)**

The images and counts below document an earlier version.

**[See the long arch, expanded park and wing interiors](Long.md)**

The current generator stores its seed and vault choice in eight bytes.

**[Compare the new white marble vault and garden with this version](Marble.md)**

This study records the ochre variant. Use `--ochre-vault` for the current version of this profile.

[![The gate, customs houses and covered quays](meridian-face.webp)](meridian-face.webp)

Eleven receding ribs still frame the flight corridor. Two customs houses now flank the approach. The smaller arches at their sides lead to stairs, workshops and the covered berths. Follow the brass rails upstairs to look down the length of the vault.

[Same cameras](#same-cameras) · [Walk the port](#walk-the-port) · [Compare seeds](#compare-seeds) · [Routes and cost](#routes-and-cost)

## Same cameras

These four pairs use seed 73, the same camera poses, valley and sky phase. The [earlier build](https://github.com/ramate-io/maybraid/tree/2e5ccd8100a7166f490972f81e3c857a8851d928) put all six cradles on solid plinths. The new rails span 3.24 m deep service pits. Stairways connect the lower aisles to the quay.

| Earlier | Revised |
| --- | --- |
| [![Launch vault before](old-span.webp)](old-span.webp) | [![Launch vault after](span.webp)](span.webp) |
| [![Harbour before](old-port.webp)](old-port.webp) | [![Harbour after](port.webp)](port.webp) |
| [![Airborne courier before](old-flight.webp)](old-flight.webp) | [![Airborne courier after](flight.webp)](flight.webp) |
| [![Rail cradle before](old-slip.webp)](old-slip.webp) | [![Rail cradle after](slip.webp)](slip.webp) |

The heaviest stones are at the vault. Thin bronze joints, glazed bands and individually set tiles carry its colours down to walking height. The translucent berth coverings stretch between curved ribs. Their outer edges carry lengths of dyed cloth and hanging lights.

Three hulls share a set of curved sections. The courier has swept fins, the ferry has paired glazed cabins and the hauler carries side-mounted containers. All three have recessed exhausts, a layered heat shield and a painted ceramic skin. The ships are static. The boarding stairs lead to sealed hatches.

## Walk the port

From the entrance, pass the desks and take a transverse passage through the wall. On the quay, climb the stair behind a shop and use a gallery bridge to reach the observation walk. The outer lane gives access to the pits even when the vessel occupies the cradle.

| Street and gallery | The next landing |
| --- | --- |
| [![Processional bridge](meridian-approach.webp)](meridian-approach.webp) | [![Customs desks](meridian-customs.webp)](meridian-customs.webp) |
| [![Passage through the arch](meridian-portal.webp)](meridian-portal.webp) | [![Quayside](meridian-floor.webp)](meridian-floor.webp) |
| [![Storehouse](meridian-shop.webp)](meridian-shop.webp) | [![Gallery stair](meridian-steps.webp)](meridian-steps.webp) |
| [![Mess tables](meridian-loft.webp)](meridian-loft.webp) | [![Observation walk](meridian-watch.webp)](meridian-watch.webp) |
| [![Boarding gallery](meridian-gallery.webp)](meridian-gallery.webp) | [![Sealed hatch](meridian-board.webp)](meridian-board.webp) |
| [![Empty rail cradle](meridian-cradle.webp)](meridian-cradle.webp) | [![Below the rails](meridian-pit.webp)](meridian-pit.webp) |
| [![Roof plan](meridian-map.webp)](meridian-map.webp) | [![Ship from the outer edge](meridian-hull.webp)](meridian-hull.webp) |

## Compare seeds

Seed 73 has a teal courier on the near right and an empty pit on the near left. Seed 114 puts a hauler and a courier in those positions. The rear passage shifts by five metres. The vault's proportions, the customs thresholds and the number of berths stay fixed.

| Seed 73 | Seed 114 |
| --- | --- |
| [![Harbour 73](port.webp)](port.webp) | [![Harbour 114](114-port.webp)](114-port.webp) |
| [![The approach 73](span.webp)](span.webp) | [![The approach 114](114-span.webp)](114-span.webp) |
| [![Docked ship 73](slip.webp)](slip.webp) | [![Docked ship 114](114-slip.webp)](114-slip.webp) |
| [![Gallery 73](meridian-gallery.webp)](meridian-gallery.webp) | [![Gallery 114](114-meridian-gallery.webp)](114-meridian-gallery.webp) |
| [![Broadside 73](meridian-broadside.webp)](meridian-broadside.webp) | [![Broadside 114](114-meridian-broadside.webp)](114-meridian-broadside.webp) |
| [![Boarding tongue 73](meridian-board.webp)](meridian-board.webp) | [![Boarding tongue 114](114-meridian-board.webp)](114-meridian-board.webp) |
| [![Outboard view 73](meridian-hull.webp)](meridian-hull.webp) | [![Outboard view 114](114-meridian-hull.webp)](114-meridian-hull.webp) |

## Routes and cost

The [512-seed survey](Survey.csv) includes all 12 sets of transverse passages and 504 combinations of stair direction and vessel placement. Each plan has two two-storey customs houses and six two-storey workshops, for 8,192 furnished floors across the survey. Adjacent bays share their boundary. Each cradle's offset is limited by the remaining space at the ends of its rails.

Read the six positions in the CSV along the positive-X quay from back to front, then along the negative-X quay from front to back. C, F and H indicate courier, ferry and hauler. A dash marks a repair cradle. Stair signs give the direction of ascent in local Z, which reverses on the negative-X quay. R, M, L and S mark repair, meals, ledgers and storage. Each upper room has a different use from the floor below.

The route tests sample floor support and clearance for a 0.34 m radius, 1.81 m high probe with a 0.2 m step allowance. They include every stair tread, the approach, each shop, the upper walks, the transverse passages, the boarding platforms and the pit centre aisles. They test selected solids and the angular openings in the vault. The tests omit curved vessel skins, fabric, plants and small decorative parts. Actual player-controller traversal and terrain contact still need a playtest.

### Layers

* A four-byte seed reconstructs the port. Each furnished floor has a one-byte address. The base includes the structure, stairs, walkways, ships and machinery. A floor becomes eligible within 18 m of its room volume and stays eligible through 22 m. The closest six eligible floors can be resident at once.
* The quarters example uses the GPU instance catalog for opaque geometry. Each swept ship section switches from 24 × 16 to 12 × 8 intervals. Small grouped exterior details can drop beyond 96 m. Work furnishings reach 16 m and small fittings reach 12 m.
* Six transparent panels reuse one mesh and one material. The renderer sorts them separately, without shadow casting. The [GPU counters](Buffers.csv) cover opaque district pages, excluding those panels, trees and terrain. Shadow counts can include the same geometry in several cascades.

Seed 73 grew from 764 placed parts to 5,728 base instances. Its fully furnished total would be 6,932. The base plus its six largest pages comes to 6,216. The highest such bound across all seeds was 6,268 instances. The software Vulkan captures show geometry workload. Hardware frame time remains unmeasured.

| Seed 73 | Resident instances | Page bytes | Template bytes | Camera triangles | Shadow triangles |
| --- | ---: | ---: | ---: | ---: | ---: |
| Harbour | 5,728 | 1,017,952 | 785,120 | 109,668 | 109,668 |
| Gate | 5,728 | 1,017,952 | 758,080 | 162,720 | 213,520 |
| Dock | 5,872 | 1,046,816 | 785,120 | 199,404 | 233,936 |
| Gallery | 6,032 | 1,078,272 | 791,840 | 127,672 | 247,364 |
| Storeroom | 6,032 | 1,078,272 | 791,840 | 159,388 | 251,048 |
| Pit | 6,026 | 1,076,232 | 837,640 | 18,872 | 220,404 |

### Reproduce

Run from the repository root. Upload bytes depend on capture order. The broadside and outboard images were taken in a fresh run for each seed. Only the selected views are included in the CSV.

```sh
cargo test --locked -p maybraid-world-playground -p urbanization-developments -p building-shaders --lib --example quarters
cargo test --locked -p urbanization-developments --lib meridian_short_corpus -- --ignored --nocapture
export MAYBRAID_VISUAL_STYLE=native MAYBRAID_SHADOWS=low MAYBRAID_CANOPY_SHADOWS=proxy
export MAYBRAID_SKY_PHASE=0.56 MAYBRAID_QUARTER_AUDIT=1
cargo run --locked -p maybraid-world-playground --example quarters -- out/meridian 73 --ochre-vault \
  span slip port flight meridian-gallery meridian-face meridian-customs \
  meridian-shop meridian-loft meridian-steps meridian-watch meridian-portal \
  meridian-pit meridian-cradle meridian-board meridian-floor meridian-map \
  meridian-approach
cargo run --locked -p maybraid-world-playground --example quarters -- out/meridian-114 114 --ochre-vault \
  span port slip meridian-gallery meridian-board meridian-approach
for seed in 73 114; do
  cargo run --locked -p maybraid-world-playground --example quarters -- "out/berths-$seed" "$seed" --ochre-vault \
    meridian-broadside meridian-hull span
done
```
