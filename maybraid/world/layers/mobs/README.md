# Mobs

Discovery streams groups from the world surface. The origin and a deterministic
82% of the other 400 m cells are eligible. Wild groups request 2–4 parties
and other generated groups request 2–5. Placement can yield fewer. Outdoor
party centers leave 48 m of space, including across adjoining cells. Each
group admits at most one hostile party, or two on a warfront.

### Seeing an encounter

| Discovery party | Spawn members | Retain existing members |
| --- | ---: | ---: |
| Herd, pack, rambles, raider | 425 m | 525 m |
| Guard, brawler, pleb | 360 m | 460 m |

Only an already populated host gets the extra 100 m. The distant members
use the same reduced, packed Kin meshes as other crowds. They still have
gameplay bodies, terrain support and brains. Keep the cost of those systems
in the moving-camera benchmark. Explicit playground overrides are unchanged.

A second grid provides peaceful encounters. Half of its 200 m cells are
eligible. The player checks for nearby parties on cell entry and after
moving 16 m. Eligible cells within 188 m of their center can wake early.
The check counts streamed parties too and stops adding groups at three
nearby parties within 200 m. This is a refill target. Travelers can arrive
later and earlier groups persist across turns. Each encounter keeps its
home cell and retreats near the edge of its 3×3 neighborhood.

About a third of herds migrate. The others graze locally, picking individual
forage positions and pausing for different durations. Hunters still travel
and spread their approaches around prey. Moving bodies steer according to
their horizontal reach, using a spatial grid for nearby neighbors.

See [Kin crowds](characters/generated/README.md) for the renderer, console
commands, comparison modes and repeatable capture examples.

## Implementation

- [`characters/generated`](characters/generated/) provides `MobCharacter<Build, Species, Inventory, Brains>`,
  the resolved `CharacterSceneRecipe`, and `MobCharacterScenesPlugin`. A scene plant
  becomes the physical NPC controller, its real inventory bag and selected firearm,
  the personality intelligence users, and a heading for the Kin renderer.
- [`scenes`](scenes/) provides `Mob<Roster, Intelligence>` and the resolved `MobScene`
  semantic LodScene. Its always-on host owns roster, affiliations, POI/journey,
  travel, hunt, tether-lock, and respawn intelligence. Only High emits character
  plants, one chunk at a time; lower levels retain the host brain. The High
  decision follows the traveling host's current transform rather than its
  original spawn anchor.
- [`barking`](barking/) provides `MobGroup`, the five group families, and the
  `MobWorldSample` / `MobWorldHosts` adapter seams. Family still comes from the
  environment sample; Guard / Brawler / Pleb hosts in Frontier, Warfront, and
  Dystopian groups plant on supplied urban-leaf / building disks. Pack members
  keep a ~2 m occupancy disk on High fulfill and death replace, remember the
  last few replace POIs, and meander with a per-slot score salt so they do not
  stack on one pin. `MaybraidWorld` selects 400 m mob cells
  from the live Richmond/Chico model configuration, generates them in a 3 km
  ring, and presents cell → group → `MobScene` hosts in a 1 km ring. Spawn
  elevation is resolved against composed Durham terrain and Richmond pads at
  presentation time and traveling hosts are fitted again as their XZ changes.
  Journeying hosts are `RoutingIntelligenceUser`s: POI goals become a coarse
  Fixed-layer corridor, and `MobTravel` lerps the tether along those hops. High
  emits `RosterRef` stubs under the host LOD
  tree; fulfill spawns character capsules unparented so host travel cannot tow
  them. Plants follow by tether and keep Avian movement for combat; they do not
  inherit host routing.
  `PendingMobGroups` remains available for focused tests and
  manual playground scenes. [`on-terrain-playground`](on-terrain-playground)
  is the pointed Durham patch (one short herd or pack, no world stream).

The world publishes one global POI for each presented grove and urban setting,
local POIs for presented storeys, and a budgeted local vegetation POI for at most
one real plant host per 48 m spatial bucket. Child POIs leave the registry with
their LOD host, so discovery never retains culled scene anchors.

High character plants are `RosterRef` stubs (`ChildOf` the host for cull only).
Fulfill spawns the live body with `MobSlot` + `MobId` off the host transform
tree. `MobSystems::Bind` resolves the live entity, installs the tether context,
and combines character-local POI interests with the mob interest table.
LOD cull despawns the stub, then the still-bound body; death replacement invokes
the same `CharacterSceneRecipe` used by initial High fulfillment and must not
use the cull path. A replacement rejected outside High is released and retried;
the default policy chooses among weighted nearby mob-interest POIs without
immediately repeating one, then uses a deterministic varied host-relative
fallback when none are available.

## Characters
Initial proposed characters are as follows:

### Build

- **Base:** base build.
- **Wraith:** generous buff to speed. Reduction to health.
- **Tank:** generous buff to health. Reduction to speed.
- **Brawler:** generous buff to strength. Reduction to agility.
- **Renegade:** small buffs to damage and speed.
- **Warrior:** small buffs to all stats. 
- **Master:** generous buffs to all stats.

### Species
All species except the fish species are included. 

### Inventory

- **Empty:** no inventory; used for animals. All quadrupeds get this and no other inventory. 
- **Clothed:** a set of clothing items. 
- **Flashy:** a set of rare clothing items.
- **Grunt:** a set of common clothing items and a generic weapon. 
- **Mercenary:** a set of rare clothing items and a rare but generic weapon. 
- **Specialist:** a set of rare clothing items and a rare weapon of a specific type. 
- **Mist:** a set of rare clothing items and a very rare weapon of a specific type. 

## Brains

- **Grazinger:** mostly for quadrupeds, has vegetation local POI. Varied combat skills.
- **Pack Hunter:** has other character local POI (like herd members). Mostly combatitive; sensitive to low health for fleeing. Varied combat skills.
- **Raider:** mostly for bipeds, has POI for other characters (mostly civilians and other raider groups) and town or urban areas. Varied combat skills. 
- **Guard:** bipeds or quadrupeds. Combatitive; sensitive to low health for fleeing. Varied combat skills but rarely low. 
- **Civilian:** bipeds or quadrupeds. Local POI. No long-range movements. Rarely combatitive; mostly fleeing. Low combat skills.
- **Roamer:** general exploring type. Local POI. Varied combat skills.
- **Brawler:** replicates FFA behavior in real world. Creates an FFA saloon. Varied combat skills.

## Discovery encounters

The seeded patterns in [roster.rs](scenes/src/roster.rs) select up to three
species for each encounter. Natural firearms require two Kin grip targets.
Guards oppose raiders. Packs, raiders and brawlers recognize the player as
a threat. The generic playground constructors keep their original ranges.

| Family | Members | Example |
| --- | ---: | --- |
| Herd | 2–10 | Hars and Ylter grazing together |
| Pack | 3–7 | A single species of Brenal, Claber or Croconot |
| Raider | 3–6 | Mygr with Brodler |
| Guard | 3–6 | Braidman with Wumbus |
| Pleb | 10–14 | Kappler, Tipple and Topple |
| Rambles | 1–7 | One or two Thumplus, or a traveling band |
| Brawler | 6–9 | Wumbus, Lero and Mygr |
