//! Kill → Enraged, free → Ward. One occurrence, one drop.

use attacks::CancelAttacks;
use bevy::prelude::*;
use encounters::{EncounterOutcome, EncounterResolved, EncounterSystems};
use lubikans::{LubikanAccountId, LubikanBodyOf, LubikanCatalog, LubikanLedger};

use crate::presentation::{BossActor, BossEncounterRoot};
use crate::tether::BossTetherChain;
use crate::unlocks::BikanwardaUnlockConfig;

/// Awarded unlock for one resolved occurrence. `first_grant` is false on repeats.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct EncounterUnlockAwarded {
	pub recipient: Entity,
	pub account: LubikanAccountId,
	pub first_grant: bool,
	pub outcome: EncounterOutcome,
}

/// Encounter-owned body and tether end with the resolved occurrence.
#[derive(Message, Clone, Copy, Debug, PartialEq, Eq)]
pub struct BikanwardaDeparted {
	pub instance: Option<Entity>,
	pub kind: BikanwardaDeparture,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum BikanwardaDeparture {
	Killed,
	Transcend,
}

pub(crate) fn configure(app: &mut App) {
	app.add_message::<EncounterUnlockAwarded>()
		.add_message::<BikanwardaDeparted>()
		.add_systems(
			PostUpdate,
			(award_unlocks, announce_departure, retire_departed_actor)
				.chain()
				.after(EncounterSystems::Resolve),
		);
}

fn award_unlocks(
	mut resolved: MessageReader<EncounterResolved>,
	mut ledgers: Query<&mut LubikanLedger>,
	body_of: Query<&LubikanBodyOf>,
	config: Res<BikanwardaUnlockConfig>,
	mut catalog: ResMut<LubikanCatalog>,
	mut awarded: MessageWriter<EncounterUnlockAwarded>,
) {
	crate::unlocks::register_unlocks(&mut catalog, &config);
	for event in resolved.read() {
		let definition = match event.outcome {
			EncounterOutcome::Killed => config.enraged(),
			EncounterOutcome::Freed => config.ward(),
		};
		let Some(recipient) = event.source else {
			continue;
		};
		let holder = body_of.get(recipient).map(LubikanBodyOf::character).unwrap_or(recipient);
		let Ok(mut ledger) = ledgers.get_mut(holder) else {
			continue;
		};
		let already = ledger.contains(LubikanAccountId::unique(definition.id));
		let account = ledger.ensure_owned(definition);
		awarded.write(EncounterUnlockAwarded {
			recipient,
			account,
			first_grant: !already,
			outcome: event.outcome,
		});
	}
}

fn announce_departure(
	mut resolved: MessageReader<EncounterResolved>,
	mut departed: MessageWriter<BikanwardaDeparted>,
) {
	for event in resolved.read() {
		let kind = match event.outcome {
			EncounterOutcome::Killed => BikanwardaDeparture::Killed,
			EncounterOutcome::Freed => BikanwardaDeparture::Transcend,
		};
		departed.write(BikanwardaDeparted { instance: event.instance, kind });
	}
}

fn retire_departed_actor(
	mut commands: Commands,
	mut departed: MessageReader<BikanwardaDeparted>,
	mut cancel: MessageWriter<CancelAttacks>,
	hosts: Query<(&BossActor, &Children), With<BossEncounterRoot>>,
	chains: Query<(), With<BossTetherChain>>,
) {
	for event in departed.read() {
		let Some(host) = event.instance else { continue };
		let Ok((actor, children)) = hosts.get(host) else { continue };
		cancel.write(CancelAttacks::all(actor.0));
		commands.entity(actor.0).try_despawn();
		for child in children.iter().filter(|child| chains.contains(*child)) {
			commands.entity(child).try_despawn();
		}
		// Quest observers still use the encounter host and its authored pose.
		commands.entity(host).remove::<BossActor>();
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::identity::{ENRAGED_DEFINITION_ID, WARD_DEFINITION_ID};
	use bevy::ecs::system::RunSystemOnce;

	#[test]
	fn departed_actor_and_tether_retire_while_the_encounter_host_remains() -> anyhow::Result<()> {
		let mut world = World::new();
		world.init_resource::<Messages<BikanwardaDeparted>>();
		world.init_resource::<Messages<CancelAttacks>>();
		let host = world.spawn(BossEncounterRoot).id();
		let actor = world.spawn(ChildOf(host)).id();
		let chain = world.spawn((ChildOf(host), BossTetherChain)).id();
		world.entity_mut(host).insert(BossActor(actor));
		world.write_message(BikanwardaDeparted {
			instance: Some(host),
			kind: BikanwardaDeparture::Transcend,
		});
		world
			.run_system_once(retire_departed_actor)
			.map_err(|error| anyhow::anyhow!("retire departed body: {error}"))?;
		assert!(world.get::<BossEncounterRoot>(host).is_some());
		assert!(world.get::<BossActor>(host).is_none());
		assert!(!world.entities().contains(actor));
		assert!(!world.entities().contains(chain));
		Ok(())
	}

	#[test]
	fn kill_maps_to_enraged_and_free_to_ward() {
		assert_eq!(ENRAGED_DEFINITION_ID, bikanwarda_lubikans::BIKANWARDA_ENRAGED_DEFINITION);
		assert_eq!(WARD_DEFINITION_ID, bikanwarda_lubikans::BIKANWARDA_WARD_DEFINITION);
	}
}
