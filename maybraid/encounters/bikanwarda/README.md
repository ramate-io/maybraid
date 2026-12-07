# Bikanwarda encounter outcomes

Maps the chained Bikanwarda identity onto Lubikan unlocks. Progress lives in
[`encounters`](../README.md). This crate does not generate world placement
([#1116](https://github.com/ramate-io/maybraid/issues/1116) /
[#1117](https://github.com/ramate-io/maybraid/issues/1117)) and does not depend
on combat-hud.

### Placement and tether

The journal site identifies the encounter host. The boss uses the shared mob
member placement and support path at an offset that leaves room for its full
quadruped body to turn beside the pillar. Supported patrol pins sit around the
pillar, within its 20.1 m horizontal leash. The shootable spiritual tether
runs from the base of the pillar to the boss's rear leg.

### Ranged combat and defence

Clear sightings within about 100 m can trigger a God Beam at the last
observed point. The beam announces that point before striking. Bray and
Parade keep their shorter attack ranges.

A Bray can raise a 70 m forcefield for five gameplay seconds. Incoming
bullets, bolts, and firearm lasers stop at its surface. Players inside
can still shoot the boss and tether. A successful hit from outside can
prompt a defensive Bray even before the boss spots the shooter. The
field can rise again 12 seconds after the previous activation.

### Outcomes

| Outcome | Unlock |
|---------|--------|
| Kill | Enraged (`LubikanDefinitionId` 2) |
| Chain break / free | Ward (`LubikanDefinitionId` 1) |

One occurrence awards exactly one of them. Duplicate signals do not add a
second ledger account. Separate occurrences can award the other, so the
inventory can hold both.

After an attributed tether break, the freeing player earns Ward and Bikanwarda
leaves using the shared movement planner. The world shows the first acquisition
and saves ownership alongside the character's completed objective. Charge and
live summon state remain session-local.

Reopening a completed character restores the scene's completion flag before
presentation. The authored site stays registered for the existing rare-return
policy. Returning in an eligible minute can start another occurrence while the
journal objective stays complete.

Unlocks go through [`LubikanLedger::ensure_owned`](../../lubikans/src/ledger.rs)
on the signal source. They do **not** clone [`LubikanSessionStore`](../../lubikans/src/plugin.rs).

[`encounters::EncounterSleepPolicy::bikanwarda`](../src/sleep.rs) governs recovery.
The body stops moving and casting at 20% health. Finishing 15 seconds of sleep
restores it to 50%. Damage to 10% interrupts recovery. The linked body rig plays
the Epiphant enter, hold, and wake clips. [#1141](https://github.com/ramate-io/maybraid/pull/1141)

### Shared content catalog

Unlocks resolve the stable character ledger through the player's body link.
Their ids and default placeholder balance row now come from
`bikanwarda-lubikans`: Ward=1, Enraged=2, capacity100 / cost25 / stock4. This
displaces the older reversed ids and isolated512 /512 defaults; it prevents
charge, unlock and summon registration from describing different accounts.
Balance remains configurable and provisional.
