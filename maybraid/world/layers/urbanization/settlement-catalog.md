# Proposed settlement catalog

[Current implementation](settlements.md) · [Lessons from the market walks](https://github.com/ramate-io/maybraid/issues/1786) · [Development studies](../../../../profiling/urbanization)

**Crossmarket sets the moderate scale.** The linked Market Block and Market Row currently in Discovery can supply streets within it. **[Three Markets](settlements.md#three-markets)** is the first playable large-city study. It uses four times Crossmarket’s land area to organize several different kinds of work, put housing within walking distance of them and leave room for the city to thin out.

## How much ground to reserve

| Scale | Reference for a test site | What must fit |
|---|---|---|
| Small | One development and its supports | A complete destination with a convincing approach and outer edge. |
| Moderate | Crossmarket, roughly 0.96 km² (980 m square equivalent) | A substantial center with surrounding neighborhoods, or several tight pockets of habitation across a comparable extent. |
| Large | Four Crossmarkets by area, roughly 3.84 km² (1,960 m square equivalent) | One city with a dominant center, distinct secondary districts, ordinary streets between them and a gradual transition to countryside. |

The dimensions are provisional fixture sizes. The 490 m market test parcel is a useful building block. None of these dimensions specifies a square pad or requires filling every parcel.

**Reserve the transition before accepting the center.** For an urban recipe, begin with the full area budget. Map the usable slopes, water, access and likely hard edges. Reserve the core, housing, services and outward routes together. On each open approach, leave room for a change in building height, a change in frontage and a final stretch of detached plots or open ground. Check the depth of each approach. A long narrow site can have the right area but nowhere for houses behind the market.

A quay, wall, ravine or corniche can end one side sharply. Protect the remaining approaches from competing centers. Move or turn the center if an approach fails. If the settlement still cannot fit, select a smaller compatible recipe before committing any pads. Never fit the towers first and discard the outskirts to make the parcel work.

## Small settlements

The test for a standalone is what the player sees on the way in, around the back and on the way out. A complete interior can still have an implausible outside edge.

| Eligible family | Development | Site condition |
|---|---|---|
| Hillside village | River Hollow, East Ridge or Confluence | Follow the bank or hillside through individual landings, lofts and rear gardens. Keep the gaps between houses. |
| River workshop | Dye Mill | The wheel meets the water and the pier has a useful approach from dry land. |
| Enclosed market | Saffron Exchange | The built perimeter reads as a medina. Both causeways need convincing landings. |
| Orchard sanctuary | Vesper | Preserve the open ground between the raised galleries and the trees around the bell. |
| Monumental precinct | Court of the Two Suns or Eclipse | Use a rise or a deliberate bridge approach. Check the exposed foundation from the reverse side. |

**Small with a limited exception.** Try Orra with one Liminal cell to carry the canal into a reed bed, a washing green and a few waterside homes. The aqueduct explains one straight edge. If the other faces still need streets of housing, use Orra within a larger settlement. Dusk Chime can also test a garden or orchard edge. Keep both out of the strict one-cell pool pending visual review.

**Reserve for larger compositions.** Black Weir needs a working riverfront and occupied banks. The Fold needs a freight approach, repair yards and worker housing. Use Bourse, Iron Hall, Ring Hall, Palm Court, Loom Gate and Meridian as parts of an urban street or industrial precinct.

**What exists.** [#1752](https://github.com/ramate-io/maybraid/pull/1752) includes the [hillside variants](developments/src/quarters/souk.rs) and [Dye Mill](developments/src/development/dye_house.rs). They need integration into [Discovery’s current quarter selection](richmond/src/developments/site.rs). Saffron Exchange, Vesper, Two Suns, Eclipse and Orra already have [quarter types](developments/src/quarters.rs). The full settlement reorganization will revisit Discovery integration. Separate issues track fresh implementations of [Shepherd’s Village](https://github.com/ramate-io/maybraid/issues/1787), [Shepherd’s Commune](https://github.com/ramate-io/maybraid/issues/1788), [Temple Complex](https://github.com/ramate-io/maybraid/issues/1789), [Ring Fort](https://github.com/ramate-io/maybraid/issues/1790), [Wizard’s Tower](https://github.com/ramate-io/maybraid/issues/1791) and [Trazaloid Tower](https://github.com/ramate-io/maybraid/issues/1792).

**Missing type.** A Wayside Court would give ordinary countryside a small destination. Fit an inn, a repair shed, a kitchen with rooms above and a shared trough around a bend. Substitute a ferry landing for the shed on a river.

## Moderate settlements • eight families

Use Crossmarket’s land budget across these families. A village family spends more of it on pasture between inhabited pockets. A dense family spends more on the streets between the core and the last houses.

| Family | Center and circulation | How it thins out and varies |
|---|---|---|
| **1. Crossmarket** | A Bourse and Iron Halls frame a weighing square. A freight street crosses a shopping street. Connect the back streets so people can bypass the square. | Workshops give way to rental courts on one arm. Shop lanes give way to stepped townhouses and garden paths on another. Bend the crossing or split the square around a well. |
| **2. Saffron Medinas** | Start with one medina. On some seeds, link two or more by a crooked souk and a second route through courtyards. Give the wholesale Exchange a cart entrance and a daily market a shaded pedestrian approach. | Fit the markets to a saddle or stagger them up a slope. A garden or service yard breaks the continuous frontage. Set Palm Court towers on one shoulder and scatter hillside homes beyond. |
| **3. Weir Borough** | Black Weir commands a millrace crossing. Orra, a dye works and drying yards occupy the banks. A service crossing keeps deliveries out of the market. | Step down through workers’ courts, wash houses and small quays to wet gardens. Favor one bank or divide the town between two. |
| **4. Orchard Villages** | Three to five compact clusters of hillside homes share a small trading green. Join the clusters along a ridge, around pasture or across a shallow valley. | Keep substantial stretches of open land between clusters. Vary which has the workshops, which has the well and which has the crowded market day. |
| **5. Bell Steps** | Dusk Chime marks a turn in a climbing shopping street. East Ridge houses open to a second street above. | Trade long switchbacks for flights of steps and little squares. Split terrace rows into pairs of homes with upper gardens, then orchards. |
| **6. Loom Gardens** | The densest moderate skyline. A close group of Loom Gate and Palm Court towers overlooks a shaded avenue, textile courts and a public pool. | Drop to mid-rise workshops, narrow rented courts, townhouse rows and garden houses. Shift the towers to one end or divide them across the avenue. Require room for every step down. |
| **7. Pilgrim Ascent** | A procession climbs from guest houses and a food market to Two Suns or Vesper. A separate route serves kitchens, hostels and gardens. | Wall only the sacred precinct. Vary the upper approach between a direct stair and a winding ascent. Let lodging taper to rest houses and groves. |
| **8. Launch Cut** | The Fold spans a trench between repair halls and a freight street. A parallel street links rented rooms, an Iron Hall and a shift square. | A retaining wall ends the industrial side. On the other side, cross smaller workshops, terraced homes and allotments. Vary the number and height of pedestrian crossings. |

## Large settlements • five cities

Each city has one plan. Its main streets pass through districts with different jobs and different peak densities. Major buildings may cluster tightly, while the housing and service streets extend well past the skyline.

| City | What holds the city together | Journey from center to countryside |
|---|---|---|
| **Three Markets** | A tall civic and wholesale center, a textile market beside the freight yards and a daily food market among homes. A public avenue and a separate delivery route serve all three. | Walk from the weighing steps through offices and shop lanes, turn through a busy neighborhood market, then pass schools, rental courts, terraced rows, detached yards and orchards. Move the secondary markets to fit grade and access. |
| **Nine Locks** | A river city with Black Weir at the principal crossing, Orra on the civic bank and a succession of working basins upstream. | Follow quays past warehouses and dye works to canal housing, mill settlements and reed beds. Vary bridge spacing and the length of the built frontage on each bank. |
| **Crown of the Ridge** | A civic summit overlooks several groups of towers along a contour boulevard. A lower Saffron district trades across the saddle. | Descend through a dense stair district, long townhouse terraces and hillside villages. Shift the skyline between ridges and preserve a ravine as open ground inside the city. |
| **Meridian Works** | The launching vault and freight interchange face a dense commercial and administrative center. Independent workers’ streets cross the service roads. | Leave the works through warehouses, shift markets, inexpensive housing, parks and garden suburbs. Keep the launch corridor clear and let the quiet side extend farther into the landscape. |
| **[Garden of Spires](settlements.md#garden-of-spires)** | A principal temple district and subsidiary clusters of Spire Courts rise over attached medinas, temple workshops and Hanging Cloisters. An elevated aqueduct feeds the gardens from a spring house through cisterns, rills and a lower basin. A service lane keeps deliveries apart from worshippers. | Leave the planted square through the pilgrimage market, baths and artisan lanes, then pass nurseries, garden homes, wayside shrines, walled orchards and groves. Gather the spires into one crown or spread them over several temple hills joined by inhabited garden valleys. |

## Reusable development work

1. **Stepped townhouse rows.** Fit short runs to a bending street. Give each entrance its own elevation and a rear access side. Split a run at a steep rise and end it in a stair or garden.
2. **Rental courts.** Turn those frontages around a shared wash yard with compact units, a narrow service passage and a second way out.
3. **Shop lanes.** Put a workshop below living quarters. Widen a bend for stalls and fit small plazas where two streets meet.
4. **Tower hills.** Give each tower a compact plinth on a contour. Join lobbies at different levels and preserve sightlines through the gaps.
5. **[Spire Court](developments/src/quarters/garth/spire.rs).** An inhabited temple landmark on a 56 × 64 m corner, wedge or stepped plot. Attached shops ring a deep hall. A switchback climbs to an ambulatory over the hall roof and an open gallery under the crown. One dominant spire with attendants, or two sister spires of unequal age joined by a high gallery. Crowns, finials and attendant pinnacles are closed scenery.
6. **[Hanging Cloisters](developments/src/quarters/garth/cloister.rs).** Terraced gardens and inhabited galleries on a 56 × 60 m plot, with up to 3 m of rise under the rear terrace. Water enters 9.6 m above the street, runs beside the upper walk and leaves at street level. Courts descend around a bent street, or two wings meet over a forked one. Both types share a 9 m upper threshold for spans owned by the settlement.

A row that owns its circulation can be a Development cell. A short piece of frontage attached to an existing street can be Liminal. A route shared by several plots belongs to Connectivity.

## First large proof • Three Markets

Reuse Crossmarket’s tested ingredients on a dry site. This isolates the cost of a continuous city before introducing river crossings or complex tower foundations. The moderate comparison should have a complete fringe of its own.

1. **Establish the control.** Fit a full Crossmarket in a roughly 980 m envelope. Keep a fixed route through the square and a high viewpoint for a skyline turn. Record the core, transition and outer approach separately.
2. **Build one larger city.** Reserve roughly 1,960 m across before placing the core. Retain the central route. Put the cloth market near the freight yards to one side and the food market in a residential district on the other. Add the ordinary streets between them and reserve an independent return route. No wilderness gaps between the three markets.
3. **Test the full gradient.** On one illustrative 980 m walk outward, leave the tallest center by 180 m, cross mixed shopping and work streets to 420 m, then lower housing to 720 m and gardens and detached plots to the edge. Vary the distances by street. Use a longer service flank and a grassy wedge on the quiet side. These are checkpoints on a walk, not concentric zoning boundaries.
4. **Reject a hollow success.** A sparse outer apron, four disconnected towns, an uncovered rectangular foundation or a skyline that ends in one abrupt step all fail the visual test. Walk both ways from a fringe home to work and to the daily market. Inspect the back of each district from the countryside.

### One plan, three streamed cell roles

Keep Development, Liminal and Connectivity. Use neighborhood plans inside Settlement to record land use, density, local seeds and junctions. They need no scene root, separate simulation or fourth streamed cell role.

- **Reservation.** [Center selection](richmond/src/settlement/centers.rs) currently compares candidates within 900 m and fits a settlement inside one selected leaf. That fixed distance cannot protect even the proposed moderate envelope. Use a dedicated parcel for the proof. For procedural placement, reserve the settlement before subdivision or claim the intersecting leaves under one deterministic owner. Include the transition in the claim. Allow deliberate shared edges later.
- **Circulation.** Current links run from one anchor to its neighbors. Plan junctions and segments with stable IDs, elevations, widths and directions so streets can loop and connect secondary centers. Give each shared stretch one owner. Only four [quarter types](developments/src/quarters/site.rs) advertise entrances. Add and walk-test entrances as each recipe needs them. All routes here stay inside the settlement.
- **Local work.** Run the [lane planner](richmond/src/settlement/lanes.rs) per group of yards between fixed exits. Its grid allocation grows with the area searched. Split long roads at junctions and keep their support while adjoining buildings unload. Use the same plan for terrain, vegetation, navigation and visual detail.
- **Residency.** [Streaming](../../lib/src/quarters.rs) admits one nearest eligible cell per frame. [Demand](richmond/src/built.rs) reaches 700 m for major cells and streets, 530 m for liminal cells, with 100 m retention. A moderate square’s center is 693 m from a corner, so nearly everything may qualify. A large square’s corner is 1,386 m away. The large proof also tests skyline continuity, streaming churn and re-entry. Measure the active cost at the densest crossing before changing radii. Preserve distant silhouettes and limit detailed admission by measured cost if necessary.

### Performance decision

- Run native fullscreen 1080p, Low shadows, fixed seed and time of day, with production collision, Kin and resident movement. Separate first visits and warm returns. Capture stills outside timing marks.
- Compare the matched central route and skyline turn across both sizes. Separately walk the full large city from outer homes through all three markets, enter a shop, leave the streaming radius and return. Verify waypoints, grounding, support, collision and resident counts after re-entry.
- Compare rolling and per-leg FPS, frame p95/p99, hitches over 33 ms, resident cells by role, admission time and backlog, actors, physics, peak memory, drawable waits and GPU time. Use Tracy and Metal on the worst entrances and turns.
- Aim for sustained 60 FPS across the route. Investigate full seconds below 60 FPS and first-use pipeline hitches separately. Require stable memory on repeat visits before expanding to the other large cities. The [earlier hillside walk](https://github.com/ramate-io/maybraid/issues/1786) measured one lane in a smaller settlement.
