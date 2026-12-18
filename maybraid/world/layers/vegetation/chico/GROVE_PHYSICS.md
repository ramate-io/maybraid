# Gameplay residency for woody groves

The generated `GrownGrove` owns one immutable plant array. A visual host can
lease it for a coverage or detail catalog. Gameplay takes independent HCSG
tickets for the same generation type. Neither consumer needs the other to
exist. Grass, foliage and decorative shoots have no bodies.

## Gameplay

- Add `GroveActor` on a world-space gameplay root. Discovery marks players
  and characters. A free camera alone never activates physics.
- `TreeKey` is the HCSG ID and stable plant ID. Each admitted tree owns a
  standalone rigid body with local capsules in one compound. Look up its
  key on that entity. Use `PinTree` for interactions extending beyond range.
- Send `TreeAction::Fell { key, angular_velocity }` for a resident tree or
  `TreeAction::Destroy(key)` even while unloaded. The falling body stays
  dynamic and pinned until sleep. The settled pose or tombstone lives in
  the session across eviction and is replayed on visual admission. Starting
  a new HCSG session clears it. Disk persistence and damage thresholds are
  outside this change.
- The [render catalog](../tree-field/README.md#rigid-motion) accepts only
  pose changes during motion. It refits affected bounds and resolves plant
  addresses again on detail swaps.

Actors share 256 m cells with 80 m overlap and 256 m extra root search for
overhangs. Allow two new tickets and four polls per frame. Actor demand takes
priority over speculative queries. The BVH tests a 0.75 s swept region, capped
at 80 m. Enter within 24 m and release beyond 40 m. The normal admission
budget is 12 bodies or 768 shapes, checked between whole compounds. Trees
within 5 m of the sweep bypass it. While the current cell has no certified
coverage, the fixed step holds horizontal velocity and leaves gravity active.

`GameplayQuery` combines Avian with nonresident fixed wood in the BVH.
A ray or projectile reaching unresolved space requests more coverage and
stops at that boundary. Pending space cannot certify visibility or cover.
A projectile expires there without a fabricated hit. Nonresident wood
reports a shared, non-damageable impact target. Resident bodies have their
own identities. The explicit comparison backend keeps the legacy kit path.

## Measurement

Use the same seed, camera route, resolution, shadows and NPC population when
comparing against #1721. Keep screenshots outside the measured window.
Separate cold generation, walking and stationary costs. Record Main App,
physics steps, Render App, drawable wait, frame p50/p95/p99, GPU vertex and
fragment times, resident memory and peak memory. Include a return leg.

Check `GrovePhysicsStats` for sources, waiting actors, queue depth, bodies,
capsules, admissions and retirements. Compare 0, 1 and several falling trees
in a stationary grove. With stable visibility, `pose_upload_bytes_total`
should grow by 32 bytes per changed tree per frame. Check that no unrelated
catalog write or collider rebuild follows. Repeat with the camera turned
away, return after settlement and check destruction across re-entry.
