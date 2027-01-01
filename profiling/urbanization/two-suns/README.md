# Court of the Two Suns

**[Compare the new street plans and walk the markets](streets/README.md)**

This page documents the [earlier interior study](https://github.com/ramate-io/maybraid/tree/0b6965acebdccda8a6ccfa33196ca89b4bd60458). The street study above supersedes the fixed rows and settlement counts shown here.

[The two approaches](#the-two-approaches) · [Under the mountain](#under-the-mountain) · [The towers](#the-towers) · [Two settlements](#two-settlements) · [Walk the court](#walk-the-court)

[![The copper crowns and the last flights up to the high court](vane-stairs.webp)](vane-stairs.webp)

The first choice comes just inside the precinct gate. Climb the open stair toward the drums, or turn along the outside of the shade pillars. Two passages lead into the rock beneath the towers. Either one brings you to a pool under a hanging light. The stair around it winds back up to the same high court.

## The two approaches

All three columns use seed 73, the same site and the same cameras. Select a frame for the full image.

| [Earlier study](https://github.com/ramate-io/maybraid/tree/00ee54e6e1c37e4393850a38ca14f0e8b93dc1cb) | Blue domes | Copper vanes |
| --- | --- | --- |
| [![Earlier approach](old-approach.webp)](old-approach.webp) | [![Domed approach](dome-approach.webp)](dome-approach.webp) | [![Copper approach](vane-approach.webp)](vane-approach.webp) |
| [![Earlier skyline](old-summit.webp)](old-summit.webp) | [![Domed skyline](dome-summit.webp)](dome-summit.webp) | [![Copper skyline](vane-summit.webp)](vane-summit.webp) |
| [![Earlier stair](old-stairs.webp)](old-stairs.webp) | [![Domed towers](dome-stairs.webp)](dome-stairs.webp) | [![Copper towers](vane-stairs.webp)](vane-stairs.webp) |

The glazed domes keep the standing stones and the broad, continuous stair. The copper version has deep folded collectors and a pair of brass lines running up six flights. Each version has 132 treads. The earlier eleven solid tower shapes have become five wider inhabited drums. The smaller shrines still sit on the rock needles and precinct wall.

## Under the mountain

| From the flank | Inside the well |
| --- | --- |
| [![Passage through the stone](vane-tunnel.webp)](vane-tunnel.webp) | [![Stair rising past the suspended lens](vane-well.webp)](vane-well.webp) |

The spiral makes three turns. At 0, 8 and 16 metres, follow a gallery around to the far side of the well. Five chambers open off each gallery. The middle one holds a reading table. The others alternate between storage and sleeping spaces according to the seed.

[![A reading chamber with bound volumes and an open scroll](vane-library.webp)](vane-library.webp)

| First landing at 8 m | Looking back from the court at 24 m |
| --- | --- |
| [![The winding stair passes the gallery](vane-turn.webp)](vane-turn.webp) | [![Three turns of the stair seen from the rim of the court](vane-eye.webp)](vane-eye.webp) |

## The towers

| Blue domes | Copper vanes |
| --- | --- |
| [![Above the inner stair](dome-court.webp)](dome-court.webp) | [![At the top of the stair](vane-court.webp)](vane-court.webp) |
| [![Cross between the domed towers](dome-bridge.webp)](dome-bridge.webp) | [![Cross between the copper towers](vane-bridge.webp)](vane-bridge.webp) |

The court is 24 metres above the avenue. Each tower has a spiral around a furnished central room. The front pair have four and three levels, the next pair nine and eleven. The lower bridge connects the front pair after one turn. The rear bridge connects the taller pair after three. Follow either rim of the well to reach the fifteen-storey central drum. Its highest occupied floor is 74.4 metres above the avenue.

| The observatory | Looking out |
| --- | --- |
| [![At the top of the central spiral](vane-crown.webp)](vane-crown.webp) | [![Looking from the high window](vane-high.webp)](vane-high.webp) |

## Two settlements

| Seed 73 · 22 homes | Seed 17 · 24 homes |
| --- | --- |
| [![Seed 73 plan](vane-plan.webp)](vane-plan.webp) | [![Seed 17 plan](other-plan.webp)](other-plan.webp) |
| [![Western lane, seed 73](vane-lane.webp)](vane-lane.webp) | [![Western lane, seed 17](other-lane.webp)](other-lane.webp) |
| [![Workshop, seed 73](vane-room.webp)](vane-room.webp) | [![Workshop, seed 17](other-room.webp)](other-room.webp) |

Both columns use copper vanes. [See the same lane under the blue domes on seed 73](dome-lane.webp).

The avenue, major landmarks and four street alignments stay fixed. Each row divides its frontage independently. The seed changes plot widths, setbacks, roof forms, workshop uses and the side of the house that leads to the sleeping room. One plot inside each row becomes a shaded garden with seating and a basin.

[![A sheltered pause in the western lane](vane-garden.webp)](vane-garden.webp)

## Walk the court

Use WASD to move and the arrow keys to look around. **R** returns to the gate and **F** goes to the high court. **L** visits the well, **K** the reading room, **B** the lower bridge and **T** the observatory. **G** visits the garden and **N** a home.

```sh
cargo run --locked -p maybraid-world-playground --example quarters -- WALK 73 --walk-suns
cargo run --locked -p maybraid-world-playground --example quarters -- DOME 73 --suns=domes approach summit stairs sun-bridge
cargo run --locked -p maybraid-world-playground --example quarters -- VANE 73 --suns=vanes sun-tunnel sun-well sun-library sun-court sun-crown sun-high
cargo run --locked -p maybraid-world-playground --example quarters -- VILLAGE 17 --suns=vanes sun-plan sun-lane sun-room
```

The seed selects a crown by default. Either override also works with `--walk-suns`.

## Checks and limits

On seed 73 the geometric walker traverses both variants in both directions, leaving the spiral at every floor to enter all 42 tower rooms. A separate 512-seed sweep builds the settlement in isolation and checks the route from the lane to each sleeping room and garden. The range was 18–26 homes plus four gardens. The chambers are built into the modelled volcanic terraces above the terrain surface.

The seed 73 study grew from 10,343 parts to 14,971 with vanes or 17,349 with domes. The quarter uses the existing GPU visibility path on supported devices. The tower stairs, furnishings and outer details have separate distance limits. The parts still occupy a static page. Production physics and GPU timings remain unverified.

Run the checks separately to include the longer settlement sweep.

```sh
cargo test --locked -p urbanization-developments both_crowns_walk
cargo test --locked -p urbanization-developments settlement_corpus -- --ignored --nocapture
cargo test --locked -p maybraid-world-playground --example quarters two_suns_returns
```
