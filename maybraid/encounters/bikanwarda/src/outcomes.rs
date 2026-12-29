//! Kill → Enraged, free → Ward. One occurrence, one drop.

use attacks::{AttackRetired, CancelAttacks};
use bevy::prelude::*;
use characters::LocomotionCapsule;
use damage::ResponsibleOwner;
use encounters::{EncounterOutcome, EncounterResolved, EncounterSystems, EncounterTimeEnabled};
use lubikans::{LubikanAccountId, LubikanBodyOf, LubikanLedger};
use maybraid_spawns_support::PendingActorSupport;
use player::{MotorIntent, MotorRequestStage, SprintRequest};

use crate::locomotion::{boss_movement, BossPursuit};
use crate::presentation::{BossActor, BossColumn, BossEncounterRoot};
use crate::sleep::BossRest;
use crate::tether::BossTetherChain;
use crate::unlocks::{sync_unlocks, BikanwardaUnlockConfig};
use movement_intelligence::{
	MovementIntelligence, MovementIntelligenceSystems, MovementLocation, MovementObjective,
	ReplanMovement,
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
			(sync_unlocks, award_unlocks, announce_departure, begin_departures, finish_departures)
				.chain()
				.after(EncounterSystems::Resolve),
		)
		.add_systems(
			Update,
			sprint_departing_boss
				.in_set(MotorRequestStage::Standard)
				.after(MovementIntelligenceSystems::Drive),
		);
}

fn award_unlocks(
	mut resolved: MessageReader<EncounterResolved>,
	mut ledgers: Query<&mut LubikanLedger>,
	body_of: Query<&LubikanBodyOf>,
	responsible: Query<&ResponsibleOwner>,
	config: Res<BikanwardaUnlockConfig>,
	hosts: Query<(&GlobalTransform, Option<&BossActor>), With<BossEncounterRoot>>,
	poses: Query<&GlobalTransform>,
	mut awarded: MessageWriter<EncounterUnlockAwarded>,
) {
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

pub(crate) const ESCAPE_DISTANCE: f32 = 30.0;
const ESCAPE_RETRY_SECS: f32 = 3.0;
const ESCAPE_STUCK_SECS: f32 = 30.0;
const ESCAPE_ANGLES: [f32; 7] = [0.0, 0.55, -0.55, 1.1, -1.1, 1.65, -1.65];

#[derive(Component, Default)]
pub(crate) struct BossEscape {
	run: Option<BossEscapeRun>,
}

struct BossEscapeRun {
	start: Vec3,
	outward: Vec2,
	attempt: usize,
	elapsed: f32,
	stalled: f32,
	progress: f32,
}

pub(crate) fn begin_departures(
	mut commands: Commands,
	mut departed: MessageReader<BikanwardaDeparted>,
	mut cancel: MessageWriter<CancelAttacks>,
	hosts: Query<(&BossActor, &Children), With<BossEncounterRoot>>,
	chains: Query<(), With<BossTetherChain>>,
	escaping: Query<(), With<BossEscape>>,
) {
	for event in departed.read() {
		let Some(host) = event.instance else { continue };
		let Ok((actor, children)) = hosts.get(host) else { continue };
		cancel.write(CancelAttacks::all(actor.0));
		for child in children.iter().filter(|child| chains.contains(*child)) {
			commands.entity(child).try_despawn();
		}
		match event.kind {
			BikanwardaDeparture::Killed => retire_body(&mut commands, host, actor.0),
			BikanwardaDeparture::Transcend if !escaping.contains(actor.0) => {
				commands
					.entity(actor.0)
					.try_remove::<(
						crate::combat::BossInCombat,
						combat_targeting::CombatTargeting,
						BossPursuit,
						meandering_intelligence::MeanderingIntelligenceUser,
						npc_intelligence::NpcIntelligence,
						poi_intelligence::PoiGoal,
						poi_intelligence::PoiGoalState,
						tether_intelligence::TetherIntelligenceUser,
						threat_management_intelligence::ThreatManagementIntelligence,
						threat_intelligence::ThreatIntelligenceUser,
						threat_intelligence::ThreatSubject,
					)>()
					.try_insert((BossEscape::default(), AttackRetired));
			}
			BikanwardaDeparture::Transcend => {}
		}
	}
}

fn finish_departures(
	time: Res<Time>,
	enabled: Res<EncounterTimeEnabled>,
	mut escaping: Query<
		(
			Entity,
			&ChildOf,
			&GlobalTransform,
			&LocomotionCapsule,
			Option<&mut MovementIntelligence>,
			&mut BossEscape,
		),
		(Without<BossRest>, Without<PendingActorSupport>),
	>,
	hosts: Query<(&BossActor, &Children), With<BossEncounterRoot>>,
	columns: Query<&GlobalTransform, With<BossColumn>>,
	mut commands: Commands,
) {
	if !enabled.0 {
		return;
	}
	for (actor, parent, pose, hull, movement, mut escape) in &mut escaping {
		let host = parent.parent();
		let Ok((binding, children)) = hosts.get(host) else { continue };
		if binding.0 != actor {
			continue;
		}
		let position = pose.translation();
		let Some(mut movement) = movement else {
			commands.entity(actor).try_insert(boss_movement(*hull, position));
			continue;
		};
		if let Some(run) = &mut escape.run {
			let distance = run.start.xz().distance(position.xz());
			if distance >= ESCAPE_DISTANCE {
				debug!(?actor, distance, "Bikanwarda completed release run");
				retire_body(&mut commands, host, actor);
				continue;
			}
			run.elapsed += time.delta_secs();
			run.stalled += time.delta_secs();
			if distance >= run.progress + 0.75 {
				run.progress = distance;
				run.stalled = 0.0;
			}
			// The escape must actually traverse the ground. An immovable body
			// gets several alternate routes before this cleanup backstop.
			if run.elapsed >= ESCAPE_STUCK_SECS
				&& run.stalled >= ESCAPE_RETRY_SECS
				&& run.attempt >= ESCAPE_ANGLES.len() - 1
			{
				debug!(
					?actor,
					distance,
					attempts = run.attempt,
					"Bikanwarda release routes blocked"
				);
				retire_body(&mut commands, host, actor);
				continue;
			}
			if !movement.plan_failures_exhausted() && run.stalled < ESCAPE_RETRY_SECS {
				continue;
			}
			run.attempt += 1;
			run.stalled = 0.0;
			debug!(?actor, distance, attempt = run.attempt, "retrying Bikanwarda release route");
		} else {
			let outward = children
				.iter()
				.find_map(|child| columns.get(child).ok())
				.and_then(|column| (position.xz() - column.translation().xz()).try_normalize())
				.unwrap_or(Vec2::X);
			debug!(?actor, ?position, "Bikanwarda started release run");
			escape.run = Some(BossEscapeRun {
				start: position,
				outward,
				attempt: 0,
				elapsed: 0.0,
				stalled: 0.0,
				progress: 0.0,
			});
		}
		if let Some(run) = &escape.run {
			let direction = Vec2::from_angle(ESCAPE_ANGLES[run.attempt % ESCAPE_ANGLES.len()])
				.rotate(run.outward);
			let point = run.start.xz() + direction * (ESCAPE_DISTANCE + 2.0);
			movement.objective = MovementObjective::Reach(MovementLocation::new(
				Vec3::new(point.x, position.y, point.y),
				0.6,
			));
			movement.adopt_plan(Vec::new());
			commands.entity(actor).try_insert(ReplanMovement);
		}
	}
}

fn sprint_departing_boss(mut actors: Query<(&BossEscape, &mut MotorIntent), Without<BossRest>>) {
	for (escape, mut intent) in &mut actors {
		if escape.run.is_none() {
			continue;
		}
		let Some(mut sample) = intent.npc() else { continue };
		sample.sprint = if sample.translation.length_squared() > 1e-4 {
			SprintRequest::Start
		} else {
			SprintRequest::Release
		};
		intent.set_npc(sample);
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
			kind: BikanwardaDeparture::Killed,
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
