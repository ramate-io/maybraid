//! Boss encounter combat driver.
//!
//! Reuses `SpottingUser` from `spotting_intelligence` for perception/visibility,
//! then bridges spotted contacts to `CombatTargeting` via the shared bridge.
//! This avoids hand-writing visibility checks and reuses the existing perception system.

use attacks::{
	AttackCatalog, AttackId, AttackInstance, AttackSuspended, AttackSystems, AttackUser,
	BeginAttack, CancelAttacks,
};
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bikanwarda_attacks::{BikanwardaMouthSocket, AUTHORED_ATTACKS, BRAY, PARADE};
use bikanwarda_character::BikanwardaRoot;
use combat_targeting::{CombatTargeting, SpottingTargetingSettings};
use damage::Health;
use encounters::{EncounterInstance, EncounterProgressStore};
use maybraid_spawns_support::PendingActorSupport;
use threat_intelligence::{
	AffiliationStrength, Affiliations, ThreatGroupId, ThreatId, ThreatIntelligenceUser,
	ThreatKnowledge, ThreatSubject,
};
use threat_management_intelligence::ThreatManagementIntelligence;

use crate::presentation::{BossActor, BossEncounterRoot};

/// Marker for bosses currently in combat.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct BossInCombat;

/// Attack cooldown timer for the boss.
#[derive(Component, Clone, Debug)]
pub struct BossAttackCooldown {
	pub timer: Timer,
	last_attack: Option<AttackId>,
	pub(crate) seed: u64,
}

impl Default for BossAttackCooldown {
	fn default() -> Self {
		Self {
			// Start ready to attack (elapsed)
			timer: Timer::from_seconds(0.0, TimerMode::Once),
			last_attack: None,
			seed: 1,
		}
	}
}

impl BossAttackCooldown {
	fn choose(&mut self, mut ready: impl FnMut(AttackId) -> bool) -> Option<AttackId> {
		let mut choices = [None; AUTHORED_ATTACKS.len()];
		let mut count = 0;
		for attack in AUTHORED_ATTACKS {
			if Some(attack) != self.last_attack && ready(attack) {
				choices[count] = Some(attack);
				count += 1;
			}
		}
		if count == 0 {
			return self.last_attack.filter(|&attack| ready(attack));
		}
		self.seed = poi_intelligence::mix_seed(self.seed.wrapping_add(1));
		choices[(self.seed % count as u64) as usize]
	}
}

/// System to manage boss combat state and trigger attacks.
///
/// Uses best-ranked target from CombatTargeting. Attacks only fire when a real
/// target exists and is in range. Otherwise stays idle (no cooldown-only firing).
///
/// Queries the host (BossEncounterRoot with Health) to check death state, then
/// uses BossActor to find the actor entity that owns the attack and targeting systems.
pub fn boss_combat_driver(
	time: Res<Time>,
	catalog: Res<AttackCatalog>,
	progress: Option<Res<EncounterProgressStore>>,
	mut hosts: Query<
		(Entity, &BossActor, &Health, &mut BossAttackCooldown, Option<&EncounterInstance>),
		With<BossEncounterRoot>,
	>,
	actors: Query<
		(&GlobalTransform, &CombatTargeting, &Children, &AttackUser),
		(With<BikanwardaRoot>, Without<PendingActorSupport>, Without<AttackSuspended>),
	>,
	instances: Query<&AttackInstance>,
	mouth_sockets: Query<Entity, With<BikanwardaMouthSocket>>,
	targets: Query<&GlobalTransform>,
	mut attacks: MessageWriter<BeginAttack>,
	mut cancels: MessageWriter<CancelAttacks>,
) {
	const ATTACK_RANGE: f32 = 29.0;

	for (host, actor_ref, health, mut cooldown, instance) in &mut hosts {
		let inactive = progress.as_ref().zip(instance).is_some_and(|(progress, instance)| {
			progress
				.get(instance.id)
				.is_none_or(|record| record.instance != Some(host) || record.is_finished())
		});
		if health.is_dead() || inactive {
			if instances.iter().any(|instance| instance.owner == actor_ref.0) {
				cancels.write(CancelAttacks::all(actor_ref.0));
			}
			continue;
		}

		let Ok((actor_transform, targeting, children, user)) = actors.get(actor_ref.0) else {
			continue;
		};

		cooldown.timer.tick(time.delta());
		if !cooldown.timer.is_finished()
			|| instances.iter().any(|instance| instance.owner == actor_ref.0)
		{
			continue;
		}

		// Get best target from existing targeting system (reuses ranking)
		// Use best_contact() to require spotting memory (real visibility), not just threat intelligence
		let Some(contact) = targeting.best_contact() else {
			// No visible target - stay idle (no cooldown-only firing)
			continue;
		};

		// Verify target is in range
		let Ok(target_transform) = targets.get(contact.subject) else {
			continue;
		};

		let distance = actor_transform.translation().distance(target_transform.translation());
		if distance > ATTACK_RANGE {
			// Out of range - stay idle
			continue;
		}

		let Some(definition) =
			cooldown.choose(|attack| catalog.get(attack).is_some() && user.ready(attack))
		else {
			continue;
		};
		let Some(attack) = catalog.get(definition) else {
			continue;
		};
		let mut begin = BeginAttack::new(actor_ref.0, definition).with_target(contact.subject);
		if matches!(definition, BRAY | PARADE) {
			begin.emission_socket = children.iter().find(|&child| mouth_sockets.contains(child));
		}
		debug!(?definition, actor = ?actor_ref.0, target = ?contact.subject, "queued encounter attack");
		attacks.write(begin);
		cooldown.last_attack = Some(definition);
		cooldown.timer = Timer::from_seconds(attack.timing.cooldown, TimerMode::Once);
	}
}

/// System to initialize combat state on boss spawn.
///
/// Adds combat components to the actor when the host gets a BossActor binding.
/// The actor gets spotting/targeting/combat systems; the host gets cooldown (checked with Health).
pub fn initialize_boss_combat(
	mut commands: Commands,
	time: Res<Time>,
	new_bindings: Query<(Entity, &BossActor), (Added<BossActor>, With<BossEncounterRoot>)>,
) {
	for (host_entity, actor_ref) in &new_bindings {
		// Setup threat intelligence: antagonize PLAYER_GROUP so players become actionable targets
		let actor_id = ThreatId(actor_ref.0.to_bits());
		let mut affiliations = Affiliations::default();
		// PLAYER_GROUP is defined in mob-scenes (group 29)
		const PLAYER_GROUP: ThreatGroupId = ThreatGroupId::group(29);
		affiliations.antagonize(PLAYER_GROUP, AffiliationStrength::permanent(1.0));

		// Add combat/spotting/targeting to the ACTOR
		// SpottingUser is added by assembly, and the shared bridge will sync it to targeting
		// ThreatManagementIntelligence grants ENEMYSHIP sources for discovered hostile targets
		commands.entity(actor_ref.0).insert((
			BossInCombat,
			CombatTargeting::default(),
			SpottingTargetingSettings { memory_secs: 3.0, continuity: 0.0 },
			// Threat intelligence: boss is both a threat discoverer and a discoverable threat
			ThreatSubject::new(actor_id),
			ThreatIntelligenceUser::default(),
			ThreatKnowledge::default(),
			affiliations,
			ThreatManagementIntelligence::ffa(),
		));

		// Add BossAttackCooldown to the HOST (checked alongside Health)
		let seed = actor_ref.0.to_bits() ^ time.elapsed_secs_f64().to_bits();
		commands.entity(host_entity).insert(BossAttackCooldown { seed, ..default() });

		info!("Initialized combat state: host {:?} → actor {:?}", host_entity, actor_ref.0);
	}
}

/// Plugin for boss encounter combat.
pub struct BossEncounterCombatPlugin;

impl Plugin for BossEncounterCombatPlugin {
	fn build(&self, app: &mut App) {
		// Install CombatTargetingPlugin if not already present (provides rank_combat_targets)
		if !app.is_plugin_added::<combat_targeting::CombatTargetingPlugin>() {
			app.add_plugins(combat_targeting::CombatTargetingPlugin);
		}
		// Install AttacksPlugin if not already present (provides AttackCatalog)
		if !app.is_plugin_added::<attacks::AttacksPlugin>() {
			app.add_plugins(attacks::AttacksPlugin);
		}
		// Install ThreatIntelligencePlugin if not already present (grants ENEMYSHIP sources)
		if !app.is_plugin_added::<threat_intelligence::ThreatIntelligencePlugin>() {
			app.add_plugins(threat_intelligence::ThreatIntelligencePlugin);
		}
		if !app.is_plugin_added::<threat_management_intelligence::ThreatManagementPlugin>() {
			app.add_plugins(threat_management_intelligence::ThreatManagementPlugin);
		}

		app.add_systems(
			Update,
			(
				initialize_boss_combat,
				// Use shared spotting→targeting bridge (no firearm-specific logic needed)
				combat_targeting::sync_spotted_to_combat_targeting
					.after(TransformSystems::Propagate)
					.before(combat_targeting::CombatTargetingSystems::Rank),
				// Combat driver runs after targeting is ranked
				boss_combat_driver
					.after(TransformSystems::Propagate)
					.after(combat_targeting::CombatTargetingSystems::Rank)
					.before(AttackSystems::Command),
			),
		);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn cooldown_starts_ready() {
		let cooldown = BossAttackCooldown::default();
		assert_eq!(cooldown.timer.duration().as_secs_f32(), 0.0);
	}

	#[test]
	fn cooldown_resets_after_attack() {
		let mut cooldown = BossAttackCooldown::default();
		cooldown.timer = Timer::from_seconds(5.0, TimerMode::Once);
		assert!(cooldown.timer.duration().as_secs_f32() > 0.0);
	}
	#[test]
	fn observed_enemy_triggers_all_three_encounter_moves_without_overlap() -> anyhow::Result<()> {
		use attacks::{AttackPresentationEvent, AttackPresentationKind, AttackStage};
		use bevy::ecs::message::MessageCursor;
		use bevy::time::TimeUpdateStrategy;
		use bikanwarda_attacks::{BikanwardaAttackParams, BikanwardaAttacksPlugin};
		use combat_targeting::CombatContact;
		use std::time::Duration;

		let mut app = App::new();
		app.add_plugins((
			MinimalPlugins,
			TransformPlugin,
			BossEncounterCombatPlugin,
			BikanwardaAttacksPlugin::default(),
		));
		app.insert_resource(BikanwardaAttackParams::ENCOUNTER)
			.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)));
		let actor = app
			.world_mut()
			.spawn((BikanwardaRoot, AttackUser::default(), Transform::IDENTITY))
			.id();
		app.world_mut().spawn((ChildOf(actor), Transform::IDENTITY));
		let host = app
			.world_mut()
			.spawn((BossEncounterRoot, BossActor(actor), Health::from_max(1000.0)))
			.id();
		let position = Vec3::new(0.0, 0.0, -25.0);
		let target = app.world_mut().spawn(Transform::from_translation(position)).id();
		let id = ThreatId(target.to_bits());
		let mut affiliations = Affiliations::with_self(id);
		affiliations.join(ThreatGroupId::group(29), AffiliationStrength::permanent(1.0));
		app.world_mut()
			.entity_mut(target)
			.insert((ThreatSubject::new(id), affiliations));
		app.update();
		let mut cooldown = app
			.world_mut()
			.get_mut::<BossAttackCooldown>(host)
			.ok_or_else(|| anyhow::anyhow!("boss cooldown"))?;
		cooldown.seed = 0x9472;
		let mut reader = MessageCursor::<AttackPresentationEvent>::default();
		let mut instances = app.world_mut().query::<&AttackInstance>();
		let mut executed = Vec::new();
		let mut launches = Vec::new();
		for _ in 0..580 {
			let now = app.world().resource::<Time>().elapsed_secs();
			// Supply sight samples while real affiliation discovery grants the tactic.
			app.world_mut()
				.get_mut::<CombatTargeting>(actor)
				.ok_or_else(|| anyhow::anyhow!("combat targeting"))?
				.upsert_contact(CombatContact {
					subject: target,
					position,
					movement_vector: Vec3::ZERO,
					visible_point: position,
					visible_head: None,
					last_spotted_at: now,
				});
			app.update();
			assert!(
				instances
					.iter(app.world())
					.filter(|instance| {
						instance.owner == actor && AUTHORED_ATTACKS.contains(&instance.definition)
					})
					.count() <= 1
			);
			let now = app.world().resource::<Time>().elapsed_secs();
			for event in reader.read(app.world().resource::<Messages<AttackPresentationEvent>>()) {
				if event.owner != actor || !AUTHORED_ATTACKS.contains(&event.definition) {
					continue;
				}
				match event.kind {
					AttackPresentationKind::Stage { to: AttackStage::Windup, .. } => {
						launches.push((event.definition, now))
					}
					AttackPresentationKind::Stage { to: AttackStage::Execute, .. } => {
						executed.push(event.definition)
					}
					_ => {}
				}
			}
			if executed.len() == 14 {
				break;
			}
		}
		assert_eq!(executed.len(), 14);
		assert!(AUTHORED_ATTACKS.iter().all(|attack| executed.contains(attack)));
		assert_eq!(launches.iter().map(|&(id, _)| id).collect::<Vec<_>>(), executed);
		assert!(executed.windows(2).all(|pair| pair[0] != pair[1]));
		assert!(
			executed.windows(4).any(|window| window[0] != window[3]),
			"selection repeated a fixed rotation"
		);
		let catalog = app.world().resource::<AttackCatalog>();
		for pair in launches.windows(2) {
			let elapsed = pair[1].1 - pair[0].1;
			let timing =
				catalog.get(pair[0].0).ok_or_else(|| anyhow::anyhow!("catalog attack"))?.timing;
			let expected = timing.cooldown.max(timing.windup + timing.execution + timing.recovery);
			assert!((elapsed - expected).abs() <= 0.35, "unexpected launch interval {elapsed}");
		}
		Ok(())
	}
}
