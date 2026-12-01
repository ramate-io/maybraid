//! Kill → Enraged, free → Ward. One occurrence, one drop.

use attacks::{AttackRetired, CancelAttacks};
use bevy::prelude::*;
use damage::ResponsibleOwner;
use encounters::{EncounterOutcome, EncounterResolved, EncounterSystems, EncounterTimeEnabled};
use lubikans::{LubikanAccountId, LubikanBodyOf, LubikanCatalog, LubikanLedger};

use crate::presentation::{BossActor, BossColumn, BossEncounterRoot};
use crate::tether::BossTetherChain;
use crate::unlocks::BikanwardaUnlockConfig;
use movement_intelligence::{
	MovementIntelligence, MovementLocation, MovementObjective, ReplanMovement,
};

/// Awarded unlock for one resolved occurrence. `first_grant` is false on repeats.
#[derive(Message, Clone, Copy, Debug, PartialEq)]
pub struct EncounterUnlockAwarded {
	pub recipient: Entity,
	pub account: LubikanAccountId,
	pub first_grant: bool,
	pub outcome: EncounterOutcome,
	pub origin: Option<Vec3>,
}

/// An outcome ends the fight and begins the encounter body's departure.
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
			(award_unlocks, announce_departure, begin_departures, finish_departures)
				.chain()
				.after(EncounterSystems::Resolve),
		);
}

fn award_unlocks(
	mut resolved: MessageReader<EncounterResolved>,
	mut ledgers: Query<&mut LubikanLedger>,
	body_of: Query<&LubikanBodyOf>,
	responsible: Query<&ResponsibleOwner>,
	config: Res<BikanwardaUnlockConfig>,
	mut catalog: ResMut<LubikanCatalog>,
	hosts: Query<(&GlobalTransform, Option<&BossActor>), With<BossEncounterRoot>>,
	poses: Query<&GlobalTransform>,
	mut awarded: MessageWriter<EncounterUnlockAwarded>,
) {
	crate::unlocks::register_unlocks(&mut catalog, &config);
	for event in resolved.read().filter(|event| event.id == crate::chained_encounter_id()) {
		let definition = match event.outcome {
			EncounterOutcome::Killed => config.enraged(),
			EncounterOutcome::Freed => config.ward(),
		};
		let Some(source) = event.source else {
			continue;
		};
		let recipient = responsible.get(source).map_or(source, |owner| owner.actor);
		let holder = body_of.get(recipient).map(LubikanBodyOf::character).unwrap_or(recipient);
		let Ok(mut ledger) = ledgers.get_mut(holder) else {
			continue;
		};
		let already = ledger.contains(LubikanAccountId::unique(definition.id));
		let account = ledger.ensure_owned(definition);
		let origin = event.instance.and_then(|instance| {
			let (host, actor) = hosts.get(instance).ok()?;
			actor
				.and_then(|actor| poses.get(actor.0).ok())
				.into_iter()
				.chain([host])
				.map(GlobalTransform::translation)
				.find(|at| at.is_finite())
		});
		awarded.write(EncounterUnlockAwarded {
			recipient,
			account,
			first_grant: !already,
			outcome: event.outcome,
			origin,
		});
	}
}

fn announce_departure(
	mut resolved: MessageReader<EncounterResolved>,
	mut departed: MessageWriter<BikanwardaDeparted>,
) {
	for event in resolved.read().filter(|event| event.id == crate::chained_encounter_id()) {
		let kind = match event.outcome {
			EncounterOutcome::Killed => BikanwardaDeparture::Killed,
			EncounterOutcome::Freed => BikanwardaDeparture::Transcend,
		};
		departed.write(BikanwardaDeparted { instance: event.instance, kind });
	}
}

const ESCAPE_SECONDS: f32 = 8.0;
const ESCAPE_DISTANCE: f32 = 20.0;

#[derive(Component)]
pub(crate) struct BossEscape {
	start: Vec3,
	elapsed: f32,
}

pub(crate) fn begin_departures(
	mut commands: Commands,
	mut departed: MessageReader<BikanwardaDeparted>,
	mut cancel: MessageWriter<CancelAttacks>,
	hosts: Query<(&BossActor, &Children), With<BossEncounterRoot>>,
	chains: Query<(), With<BossTetherChain>>,
	columns: Query<&GlobalTransform, With<BossColumn>>,
	mut movers: Query<(&GlobalTransform, &mut MovementIntelligence, Has<BossEscape>)>,
) {
	for event in departed.read() {
		let Some(host) = event.instance else { continue };
		let Ok((actor, children)) = hosts.get(host) else { continue };
		cancel.write(CancelAttacks::all(actor.0));
		for child in children.iter().filter(|child| chains.contains(*child)) {
			commands.entity(child).try_despawn();
		}
		if event.kind == BikanwardaDeparture::Transcend {
			if let (Ok((pose, mut movement, escaping)), Some(column)) =
				(movers.get_mut(actor.0), children.iter().find_map(|child| columns.get(child).ok()))
			{
				if escaping {
					continue;
				}
				let start = pose.translation();
				let anchor = column.translation();
				// Leave room for a visible run even if fighting at the leash edge.
				let radius = ESCAPE_DISTANCE.max(start.xz().distance(anchor.xz()) + 12.0);
				movement.ability.candidate_budget.horizon = radius + 2.0;
				movement.objective =
					MovementObjective::FleeFrom(MovementLocation::new(anchor, radius));
				movement.adopt_plan(Vec::new());
				commands
					.entity(actor.0)
					.try_remove::<(
						crate::combat::BossInCombat,
						combat_targeting::CombatTargeting,
						firearm_intelligence::FirearmIntelligence,
						firearm_intelligence::FirearmMovementIntelligence,
						meandering_intelligence::MeanderingIntelligenceUser,
						npc_intelligence::NpcIntelligence,
						poi_intelligence::PoiGoal,
						poi_intelligence::PoiGoalState,
						tether_intelligence::TetherIntelligenceUser,
						threat_management_intelligence::ThreatManagementIntelligence,
						threat_intelligence::ThreatIntelligenceUser,
						threat_intelligence::ThreatSubject,
					)>()
					.try_insert((
						BossEscape { start, elapsed: 0.0 },
						AttackRetired,
						ReplanMovement,
					));
				continue;
			}
		}
		retire_body(&mut commands, host, actor.0);
	}
}

fn finish_departures(
	time: Res<Time>,
	enabled: Res<EncounterTimeEnabled>,
	mut escaping: Query<(Entity, &ChildOf, &GlobalTransform, &mut BossEscape)>,
	hosts: Query<&BossActor, With<BossEncounterRoot>>,
	mut commands: Commands,
) {
	if !enabled.0 {
		return;
	}
	for (actor, parent, pose, mut escape) in &mut escaping {
		escape.elapsed += time.delta_secs();
		if escape.elapsed >= ESCAPE_SECONDS
			|| escape.start.xz().distance(pose.translation().xz()) >= ESCAPE_DISTANCE
		{
			let host = parent.parent();
			if hosts.get(host).is_ok_and(|binding| binding.0 == actor) {
				retire_body(&mut commands, host, actor);
			} else {
				commands.entity(actor).try_despawn();
			}
		}
	}
}

fn retire_body(commands: &mut Commands, host: Entity, actor: Entity) {
	commands.entity(actor).try_despawn();
	// The host keeps the authored occurrence and its stable quest identity.
	commands.entity(host).try_remove::<BossActor>();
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
			.run_system_once(begin_departures)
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
