# Proposed settlement catalog

[Current implementation](settlements.md) · [Lessons from the market walks](https://github.com/ramate-io/maybraid/issues/1786) · [Development studies](../../../../profiling/urbanization)

**Start with Crossmarket.** Keep the best-tested market street and make a second street cross it at a busy public square. Walk diagonally in from a hillside house, through a quiet street of small shops, into the crowd under Overhang. Leave through the tradesmen’s yards on the other side. The change in scale and use along that walk is the first proof of a large settlement.

These are proposed recipes. The current linked recipes are Market Block and Market Row. Scale describes how much ground a settlement organizes. A single shipyard can be taller than the center of a large city.

## Small • one development

Reuse the development footprint and required terrain support. Retain internal courts, alleys and bridges inside that Development cell. Keep the location of an outward entrance for a future regional connection. Avoid a second pad or compulsory ring of infill.

| Family | Candidates | Why stop at one cell? |
|---|---|---|
| Villages | Shepherd’s Village, Shepherd’s Commune | Individual pads or graded lanes already organize a cluster of homes. |
| Hillside settlements | River Hollow, East Ridge, Confluence | The shopfronts, upper doors, rear gardens and crossings make a complete neighborhood on uneven ground. Treat these as variants of one family. |
| Market destinations | Saffron Exchange, Dusk Chime, Ring Hall | A traveler can arrive for trade or a gathering. Use Ring Hall sparingly as a fairground with one public approach. |
| Working settlements | Dye Mill, Orra, Black Weir, The Fold | A workshop on a river, streets of canal houses, a millrace or a launch trench organizes the whole place. Keep the Dye Mill a small worksite. |
| Sacred and civic landmarks | Court of the Two Suns, Eclipse, Vesper, Temple Complex | A clear arrival, ascent or procession leads to the landmark. Preserve open views of the crown or bell. |
| Remote strongholds and industry | Ring Fort, Wizard’s Tower, Meridian | Reserve rare sites for a defensive approach, isolated tower or shipyard with a clear launch axis. |

**Availability.** [Discovery’s selector](richmond/src/developments/site.rs) already knows the [quarter forms](developments/src/quarters.rs) of Saffron Exchange, Dusk Chime, Ring Hall, Orra, Black Weir, The Fold, Two Suns, Eclipse, Vesper and Meridian. Some currently try a neighbor first. The shepherds, fort, tower and temple exist in the older site catalog. [Hillside markets](developments/src/quarters/souk.rs) and the [Dye Mill](developments/src/development/dye_house.rs) need placement and presentation integration before they can be selected this way. A standalone does not imply that every landmark simulates a household.

Prefer Bourse, Iron Hall, Palm Court and Loom Gate as urban ingredients. A lone high-rise or suburban tract usually needs a street beyond its boundary to explain why it is there.

**Missing small type — Wayside Court.** An inn, a repair shed, a few beds over a kitchen, a water trough and an open yard. A ferry landing can replace the shed at a river. This gives a remote stretch of landscape an ordinary destination without a specialized industry or monument.

## Moderate • eight families

Use the current market parcel as the reference. Each family has a distinct circulation pattern. Vary which branches survive, where people work and how the outer edge meets the terrain. The open or walled choice belongs to the fitted site. A closed edge can enclose just a precinct.

| Family | Plan and everyday walk | Seed and terrain variation |
|---|---|---|
| 1. Market Quarter | Bourse and Iron Hall share a through street. Side courts lead to shop houses and wells. | Compact Market Block or graded Market Row. Try a planted wall walk on a common terrace. Otherwise wind lanes through detached yards. |
| 2. Saffron Medina | Enter the Exchange through a low, crooked bazaar. Climb past hillside shops to a Palm Court skyline on one shoulder. | Fork the souk around a garden, move the towers to the other side or omit them on narrow sites. Preserve long views down the steps. |
| 3. Dyers’ Reach | A Dye Mill works the bank. Orra or Black Weir faces drying yards and workers’ courts across a channel. | One busy bank with a ferry yard, or two banks with a footbridge and a heavier service crossing. Keep flood ground open. |
| 4. Orchard Villages | Two to four tight shepherd and hillside clusters share one green, a well and a small market shelter. | A crescent around pasture, a fork in a valley or pockets separated by orchards. Walk through open ground between inhabited knots. |
| 5. Bell Steps | Dusk Chime marks a turn on a climbing commercial street. East Ridge houses have a second address on the street above. | Switchbacks or branching stairs, one or two small plazas, terraced gardens on the steepest flank. |
| 6. Loom Courts | Loom Gate textile yards sit behind a shaded pedestrian avenue lined with repeated workshop housing. | Keep a single craft and vary courtyard depth, passages between them and whether the avenue ends at a garden or turns toward a second loom yard. |
| 7. Pilgrim Close | A sanctuary or Vesper crowns a procession from guest houses, a food court and a rest garden. A side lane serves the kitchens. | A straight stair for a short climb or a spiraling ascent. Wall the sacred precinct and let lodging taper into trees. |
| 8. Launch Ward | The Fold or a freight Bourse fronts a service road with repair sheds, an Iron Hall and compact rented rooms. | Split freight and pedestrian streets across a trench or stack them on a slope. Use a retaining wall and open work yards along the rough edge. |

## Large • four cities

Use roughly **four times the land area** of the moderate reference. Doubling each dimension gives a 980 m square test envelope from the 490 m wide flat-market fixture. This is a test size. The occupied shape follows terrain and access. The city owns one street hierarchy and several functions. Leave some flanks abrupt where the geography or industry warrants it.

| City | Center | Middle and edge | Variation |
|---|---|---|---|
| **Crossmarket** | Bourse and Iron Hall front a crossing with a public well, weighing court and civic steps. | A freight street leads to workshops and rental courts. A quieter transverse street leads through shop houses and townhouses to gardens and detached homes. | A second square or a bent cross street. Shift the dense center toward the easier approach. Keep the service side denser farther out. |
| **Nine Locks** | Black Weir controls a crossing between Orra and the wholesale market. | Staggered quays, dye works and housing courts follow the banks. Mill hamlets and reed beds trail off upstream. | Vary channel bends, bridge locations and the balance of the banks. Reserve a dry return route if a crossing fails. |
| **Crown of the Ridge** | A civic summit above a saddle of Palm Court towers and a Saffron Exchange. | A contour boulevard serves tower groups. Stairs descend through Bell Steps, terraced rows and scattered hillside houses. | Trade the dominant ridge between temple and towers. Split one slope into two ridges, leaving the ravine unbuilt. |
| **Meridian Works** | The launching vault and freight interchange face a dense administrative and commercial quarter. | Parallel service streets feed warehouses, workshops and inexpensive housing. A park and garden suburbs face the quiet side. | Preserve the launch corridor. Change the angle of the workers’ street, add a second shift market or terminate a branch in a repair basin. |

## Reusable development work

Start with **stepped townhouse rows**. A short frontage takes a polyline, a series of independently fitted thresholds and a rear access side. Vary building width and floor count. Split at a bend or an excessive rise. A run can end in a stair or garden without imposing a rectangular pad on the entire street.

Reuse those frontages in **rental courts** (small units, shared wash yard, narrow service passage) and **shop lanes** (workshop below, rooms above, a widened corner for stalls). Add **tower hills** for Crown of the Ridge. Give each tower a compact plinth on a contour, join lobbies at different levels and preserve sightlines through the gaps. Use a Development cell when the row owns its circulation, or a Liminal cell for a short piece of frontage attached to an existing street.

## Crossmarket proof

Use one large reservation on known dry terrain in a development fixture first. Measure the same chunk of ground with a moderate market, then a dense crossing, then the full fringe. Keep the central street and the camera route fixed. Include a clear, reproducible high point looking back over the entire city.

| Part of test plan | Build first | What to verify |
|---|---|---|
| Crossing | Keep a clear junction between two short market streets. Place three or four major buildings around the square with entrances facing actual walking space. | Sightlines into all four arms. A cart route avoids the public well. No approach runs into the side of a hall. |
| Middle | Give the freight arm a loading court and compact housing. Give the quieter arm shopfronts, stepped rows and a small garden. Add a second route between them. | A resident can reach work without backtracking through the main square. A player can take the longer route home. |
| Fringe | Leave one grassy wedge open almost to the center. Follow a contour with a partial loop, detached yards and a few well paths. | From the country, roof height and street enclosure increase in stages. From above, no rectangular clearing surrounds the city. |

### One plan, three streamed cell roles

Keep Development, Liminal and Connectivity. Add a **coarse neighborhood plan** inside Settlement only if it helps partition the work. It can be a list of areas with a use, a density range, a local seed and shared street junctions. It needs no scene root, independent simulation or fourth kind of streamed cell.

1. **Reserve ground once.** Today [center selection](richmond/src/settlement/centers.rs) compares candidates 900 m apart and the settlement fits inside one selected leaf. The proof can use a dedicated parcel. For procedural deployment, reserve enough space before allocating smaller leaves, or claim overlapping leaves with a deterministic owner. Resolve conflicts using actual occupied bounds. The present 900 m rule alone cannot ensure space for a large footprint or deliberately adjoining cities.
2. **Plan junctions before lots.** The current links run from one anchor to its neighbors. Represent the large layout as junctions and street segments with stable IDs, elevations, widths and directions. Give every shared segment one owner. Support loops and links between non-anchor blocks. Reserve frontage only after checking the grade. Only four [quarter types](developments/src/quarters/site.rs) expose street entrances today. Add and walk-test other entrances as each recipe needs them.
3. **Bound local work.** Use the [lane planner](richmond/src/settlement/lanes.rs) per group of yards with fixed exits. It allocates a grid over its input bounds. Keep the search within a neighborhood. Split a long road at stable junctions. Preserve collision and actor support while adjacent buildings unload. Use the same plan for terrain, vegetation, navigation and visual detail.
4. **Measure what is resident.** [Streaming](../../lib/src/quarters.rs) admits one nearest eligible cell per frame. [Demand](richmond/src/built.rs) is 700 m for major cells and streets, 530 m for liminal cells, with 100 m retention. The center of a 980 m square is only 693 m from a corner. The whole city could qualify for major-cell admission from the square. Counting children alone cannot bound that workload. First measure current behavior. If necessary keep far silhouettes and street alignments, then admit detailed geometry by distance to the actual cell bounds and measured build cost. Keep interiors, collision detail and active people near the walk.

### Performance decision

- Run native fullscreen 1080p, Low shadows, fixed seed and time of day, with production collision, Kin and resident movement. Use separate first-visit and warmed return runs. Capture stills outside the timing marks.
- Walk from countryside through the square, rotate toward the full skyline, enter a shop or home, move along the service street and return by the outer loop. Leave the streaming radius and revisit. Repeat from the opposite side. Validate each waypoint, grounding and pending support. Check for duplicated residents or missing routes on return.
- Compare per-leg and rolling frame times, p95/p99, every frame over 33 ms, cell counts by role, admission times and queue depth, actor and physics counts, memory, drawable waits and GPU time. Compare worst turns and entrances with Tracy and Metal. Report first-use pipelines separately.
- Aim for sustained 60 FPS on every section. Flag any full second below 60 FPS and investigate hitches separately. Require repeatable performance with stable memory on re-entry before scaling out the other three families. The [moderate hillside timing](https://github.com/ramate-io/maybraid/issues/1786) is a reference for that walk only.
