# Bikanwarda Lubikan charge rules

[#1136](https://github.com/ramate-io/maybraid/issues/1136): affiliation combat weights and
Sope's Banyan forest occupancy for the equipped Bikanwarda account.

Bikanwarda (Ward) and Bikanwarda (Enraged) each start at 0 charge. Activation
spends 25 charge, and the account caps at 100 charge (four activations). The HUD
bar shows current charge in points.

This crate depends on [`lubikans`](../) and [`occupancy-rewards`](../../occupancy-rewards). It
does not change Self charge, healing, or the generic Self combat award in `lubikans`.

## Combat

| Victim class | Hit | Kill bonus |
|--------------|--------|------|
| Animal (herd / pack) | −5 | −10 |
| Raider | +5 | +25 |

A lethal hit applies both columns. Neutral victims and zero-effect hits award
no charge. Combat credit goes to the equipped account for player-attributed hits.

Classification uses [`ThreatGroupId`](../../intelligence/threat/src/id.rs) memberships aligned
with [`mob_scenes::brain`](../../world/layers/mobs/scenes/src/brain.rs). Victim class is
snapshotted on first qualifying hit so identity survives retirement before Award runs.

Generic [`LubikanCombatAward`](../src/award.rs) applies only while Self is equipped; Bikanwarda
accounts are credited here.

## Occupancy

+5 charge every five seconds in a **forest cell** that publishes
[`ConstructionTag::SOPES_BANYAN`](../../occupancy-rewards/src/tag.rs) (semantic HCSG metadata,
not rendered trees). The form must be equipped at the award tick. Leaving the cell resets
the timer, and overlapping qualifying areas do not stack.

## Encounter pillar

Within 30 meters of the loaded Bikanwarda pillar, every five seconds of
active play adds up to 25 charge to each owned form. Both forms can refill
regardless of which is equipped, up to their normal 100-point stock cap.
The pillar remains a charge source after the fight while its scene is
loaded. Leaving the radius or streaming the pillar out resets progress
through the current five-second interval. Pausing freezes that progress.

## Registration

```rust
app.add_plugins(BikanwardaLubikansPlugin::default());
```

Optional: `BikanwardaLubikansPlugin::extend_occupancy_rules(&mut RewardRuleSet)` to merge the
forest rule without replacing Self demonstration rules.
