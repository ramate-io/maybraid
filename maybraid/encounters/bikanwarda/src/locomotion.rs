//! Drive the encounter actor through the shared NPC movement stack.
//!
//! The pillar stays a static [`BossColumn`]. The child physics actor uses
//! [`player::apply_character_controller`], a [`tether_intelligence`] leash around
//! that pillar, meandering patrol pins, and shared movement toward spotted
//! combat contacts. Gait comes from [`player::drive_player_locomotion`].

use std::collections::HashMap;
use std::f32::consts::TAU;

use avian3d::prelude::{CollisionLayers, SpatialQuery, SpatialQueryFilter};
use bevy::prelude::*;
use bevy::transform::TransformSystems;
use bikanwarda_character::{
	encounter_meters, hit_complex_collider, BikanwardaAnchors, BikanwardaChainAnchor,
	BikanwardaRoot,
};
use characters::{CharacterHeading, CharacterRoot, LocomotionCapsule};
use combat_targeting::CombatTargeting;
use encounters::EncounterTimeEnabled;
use firearm_intelligence::FirearmIntelligencePlugin;
use lod_avian::PhysicsInteractionLayer;
use maybraid_spawns_support::PendingActorSupport;
use meandering_intelligence::{MeanderingIntelligencePlugin, MeanderingIntelligenceUser};
use movement_intelligence::{
	MovementIntelligence, MovementIntelligencePlugin, MovementIntelligenceSystems,
	MovementLocation, MovementObjective, ReplanMovement, ReplanThreshold,
};
use movement_intelligence_avian::AvianMovementSurface;
use movement_realization::MovementRealizationPlugin;
use npc_intelligence::{NpcIntelligence, NpcIntelligencePlugin};
use player::{bind_hurtbox_host, HitVolumeCollider, PlayerPlugin, PlayerSystems, PlayerYawOwner};
use poi_intelligence::{
	PoiId, PoiIntelligencePlugin, PoiIntelligenceUser, PoiInterests, PoiKind, PoiKnowledge,
	PoiObservation, PoiSource, PoiSystems, PoiVisitState,
};
use spotting_intelligence::SpottingUser;
use tether_intelligence::{
	install_tether, Tether, TetherIntelligenceUser, TetherObjective, TetherPlugin, TetherSystems,
};

use crate::combat::has_current_sight;
use crate::defence::BossDefence;
use crate::presentation::{
	BossActor, BossColumn, BossEncounterRoot, BossPedestal, COLUMN_OFFSET_XZ, PEDESTAL_RADIUS,
};

/// Horizontal leash around the pillar, extended to 2.5 times its original reach.
pub const BOSS_TETHER_RADIUS: f32 = encounter_meters(24.0) * 2.5;

const PATROL_KIND: PoiKind = PoiKind::new("bikanwarda/patrol");
pub(crate) const PATROL_PIN_COUNT: u32 = 4;
const PATROL_ARRIVAL_RADIUS: f32 = encounter_meters(5.0);
/// Retry cadence once SpatialQuery is present but some pins still lack Fixed support.
pub(crate) const PATROL_SNAP_RETRY_SECS: f32 = 0.25;

/// Give the quadruped room to turn without its fore or aft silhouette sweeping the pedestal.
pub(crate) fn column_clearance(hull: LocomotionCapsule) -> f32 {
	let turning_radius = hull
		.hit_capsule()
		.map_or(hull.radius, |hit| hit.along.abs() + hit.length * 0.5 + hit.radius);
	PEDESTAL_RADIUS + turning_radius + encounter_meters(1.0)
}

pub(crate) fn actor_spawn_offset(hull: LocomotionCapsule) -> Vec3 {
	let offset = COLUMN_OFFSET_XZ - COLUMN_OFFSET_XZ.normalize() * column_clearance(hull);
	Vec3::new(offset.x, 0.0, offset.y)
}

fn patrol_ring_radius(hull: LocomotionCapsule) -> f32 {
	// Reserve arrival tolerance so the chord between adjacent pins clears the
	// column even when the previous goal was completed at the near edge.
	(column_clearance(hull) + PATROL_ARRIVAL_RADIUS) / (TAU / (2.0 * PATROL_PIN_COUNT as f32)).cos()
}

/// World-space patrol pin on the ring around the live pillar.
///
/// Half-step rotation keeps the spawn pose (column offset along +X) off the
/// pins so `not_already_there` does not skip the first reachable goal.
pub(crate) fn patrol_pin_world(
	column_world: Vec3,
	actor_y: f32,
	index: u32,
	hull: LocomotionCapsule,
) -> Vec3 {
	let angle = TAU * (index as f32 + 0.5) / PATROL_PIN_COUNT as f32;
	Vec3::new(column_world.x, actor_y, column_world.z)
		+ Vec3::new(angle.cos(), 0.0, angle.sin()) * patrol_ring_radius(hull)
}

pub struct BossEncounterLocomotionPlugin;

impl Plugin for BossEncounterLocomotionPlugin {
	fn build(&self, app: &mut App) {
		if !app.is_plugin_added::<TetherPlugin>() {
			app.add_plugins(TetherPlugin);
		}
		if !app.is_plugin_added::<PoiIntelligencePlugin>() {
			app.add_plugins(PoiIntelligencePlugin);
		}
		if !app.is_plugin_added::<MeanderingIntelligencePlugin>() {
			app.add_plugins(MeanderingIntelligencePlugin);
		}
		if !app.is_plugin_added::<NpcIntelligencePlugin>() {
			app.add_plugins(NpcIntelligencePlugin);
		}
		app.add_systems(
			Update,
			(
				orient_boss_toward_spotted_target
					.after(combat_targeting::CombatTargetingSystems::Rank)
					.before(PlayerSystems::Locomotion),
				drive_boss_pursuit
					.after(combat_targeting::CombatTargetingSystems::Rank)
					.after(PoiSystems::Drive)
					.before(TetherSystems::Write)
					.before(TetherSystems::Reclaim)
					.before(MovementIntelligenceSystems::Replan),
				align_boss_chain_anchors.after(PlayerSystems::Locomotion),
			),
		);
		// Encounter behavior starts after the shared actor settles on support.
		// The propagated pose is used for the first movement objective.
		app.add_systems(PostUpdate, initialize_boss_locomotion.after(TransformSystems::Propagate));
		app.add_systems(Update, snap_boss_patrol_pins_to_fixed_ground.before(PoiSystems::Select));
	}
}

/// Marks patrol knowledge that has been snapped onto Fixed ground around the
/// live pillar. Geometric ring seeds are not walkable until this runs.
#[derive(Component, Clone, Copy, Debug, Default)]
struct PatrolPinsSnapped;

/// Pending Fixed-ground snaps. Selection only sees pins this state has observed.
#[derive(Component, Clone, Debug)]
pub(crate) struct PatrolPinSnapState {
	pending: u8,
	next_attempt_at: f32,
	pub(crate) attempts: u32,
}

impl PatrolPinSnapState {
	fn new() -> Self {
		Self { pending: (1u8 << PATROL_PIN_COUNT) - 1, next_attempt_at: 0.0, attempts: 0 }
	}

	fn is_pending(&self, index: u32) -> bool {
		index < PATROL_PIN_COUNT && self.pending & (1 << index) != 0
	}

	fn mark_snapped(&mut self, index: u32) {
		if index < PATROL_PIN_COUNT {
			self.pending &= !(1 << index);
		}
	}

	pub(crate) fn pending_count(&self) -> u32 {
		u32::from(self.pending.count_ones())
	}
}

pub(crate) fn patrol_pin_id(index: u32) -> PoiId {
	PoiId(0xB1A1_0001 + u64::from(index))
}

fn snap_xz_to_fixed(
	spatial: &SpatialQuery,
	filter: &SpatialQueryFilter,
	xz: Vec2,
	actor_y: f32,
	feet_below_origin: f32,
	max_fall: f32,
) -> Option<(Vec3, Entity)> {
	let lift = feet_below_origin.max(0.4) + 2.0;
	let origin = Vec3::new(xz.x, actor_y + lift, xz.y);
	let hit = spatial.cast_ray(origin, Dir3::NEG_Y, lift + max_fall + 2.0, true, filter)?;
	if hit.distance < 0.02 {
		return None;
	}
	Some((Vec3::new(xz.x, origin.y - hit.distance + feet_below_origin, xz.y), hit.entity))
}

fn reachable_patrol_pin(
	spatial: &SpatialQuery,
	filter: &SpatialQueryFilter,
	column: Vec3,
	actor_y: f32,
	hull: &LocomotionCapsule,
	index: u32,
	blocked: &[Entity],
) -> Option<Vec3> {
	let min_radial = patrol_ring_radius(*hull);
	let max_radial = BOSS_TETHER_RADIUS - hull.radius.max(0.4);
	let seed = patrol_pin_world(column, actor_y, index, *hull);
	let direction = (seed.xz() - column.xz()).normalize_or_zero();
	let rings = [min_radial, (min_radial + max_radial) * 0.5, max_radial];
	for radius in rings {
		if radius < min_radial || radius > max_radial {
			continue;
		}
		let xz = column.xz() + direction * radius;
		let Some((snapped, hit)) = snap_xz_to_fixed(
			spatial,
			filter,
			xz,
			actor_y,
			hull.half_height(),
			hull.radius.max(0.4) + encounter_meters(1.2),
		) else {
			continue;
		};
		if !blocked.contains(&hit) {
			return Some(snapped);
		}
	}
	None
}

fn snap_boss_patrol_pins_to_fixed_ground(
	time: Res<Time>,
	spatial: Option<SpatialQuery>,
	mut bosses: Query<
		(Entity, &GlobalTransform, &mut PoiKnowledge, &LocomotionCapsule, &mut PatrolPinSnapState),
		(With<BikanwardaRoot>, Without<PatrolPinsSnapped>),
	>,
	hosts: Query<(&BossActor, &Children), With<BossEncounterRoot>>,
	columns: Query<(Entity, &GlobalTransform), With<BossColumn>>,
	pedestals: Query<Entity, With<BossPedestal>>,
	mut commands: Commands,
) {
	let Some(spatial) = spatial else {
		return;
	};
	let filter = SpatialQueryFilter::from_mask(PhysicsInteractionLayer::Fixed);
	let now = time.elapsed_secs();
	for (entity, actor_gt, mut knowledge, hull, mut snap) in &mut bosses {
		if now < snap.next_attempt_at {
			continue;
		}
		let Some((_, children)) = hosts.iter().find(|(actor, _)| actor.0 == entity) else {
			continue;
		};
		let Some((column_entity, column_gt)) =
			children.iter().find_map(|child| columns.get(child).ok())
		else {
			continue;
		};
		let pedestal = children.iter().find(|&child| pedestals.contains(child));
		let mut blocked = vec![column_entity, entity];
		if let Some(pedestal) = pedestal {
			blocked.push(pedestal);
		}
		let column = column_gt.translation();
		let actor_y = actor_gt.translation().y;
		snap.attempts = snap.attempts.saturating_add(1);
		snap.next_attempt_at = now + PATROL_SNAP_RETRY_SECS;
		for i in 0..PATROL_PIN_COUNT {
			if !snap.is_pending(i) {
				continue;
			}
			let Some(position) =
				reachable_patrol_pin(&spatial, &filter, column, actor_y, hull, i, &blocked)
			else {
				continue;
			};
			let mut source = PoiSource::OBJECTIVE;
			source.insert(PoiSource::EXTERNAL);
			knowledge.observe(
				PoiObservation {
					user: entity,
					id: patrol_pin_id(i),
					entity: None,
					kind: PATROL_KIND,
					position,
					arrival_radius: PATROL_ARRIVAL_RADIUS,
					salience: 1.0,
					confidence: 1.0,
					source,
				},
				now,
			);
			snap.mark_snapped(i);
		}
		if snap.pending_count() == 0 {
			commands.entity(entity).insert(PatrolPinsSnapped);
		}
	}
}

fn initialize_boss_locomotion(
	mut commands: Commands,
	bindings: Query<(Entity, &BossActor, &Children), With<BossEncounterRoot>>,
	columns: Query<Entity, With<BossColumn>>,
	actors: Query<
		(&LocomotionCapsule, &GlobalTransform, &ChildOf),
		(
			With<BikanwardaRoot>,
			Without<PendingActorSupport>,
			Without<NpcIntelligence>,
			Without<crate::outcomes::BossEscape>,
		),
	>,
	visuals: Query<(Entity, &ChildOf), With<CharacterRoot>>,
) {
	for (host, actor_ref, children) in &bindings {
		let Ok((&hull, pose, parent)) = actors.get(actor_ref.0) else {
			continue;
		};
		if parent.parent() != host {
			continue;
		}
		let Some(column_entity) = children.iter().find(|&child| columns.contains(child)) else {
			continue;
		};

		bind_hurtbox_host(&mut commands, actor_ref.0, host);
		commands.entity(actor_ref.0).insert((
			HitVolumeCollider(hit_complex_collider(hull)),
			CollisionLayers::new(
				[PhysicsInteractionLayer::Fixed, PhysicsInteractionLayer::Animated],
				[PhysicsInteractionLayer::Fixed, PhysicsInteractionLayer::Animated],
			),
			ReplanMovement,
		));

		commands.entity(column_entity).insert(Tether);

		let objective = TetherObjective::Tether(column_entity, BOSS_TETHER_RADIUS);
		// Default added_radius/stuck_timeout let the motor walk ~2 m past the
		// leash before the brain writes a pull. Reclaim before the hull reaches
		// it so a grounded motor has room to brake between pursuit ticks.
		let mut tether = TetherIntelligenceUser::new(objective)
			.with_added_radius(0.0)
			.with_stuck_timeout(0.0)
			.with_clearance(hull.radius.max(0.4));
		tether.enabled = true;
		install_tether(&mut commands, actor_ref.0, tether);

		let movement = boss_movement(hull, pose.translation());

		let knowledge = PoiKnowledge::default();

		let mut meandering = MeanderingIntelligenceUser::new(BOSS_TETHER_RADIUS);
		meandering.linger_secs = 1.5;
		meandering.selection_interval = 0.25;
		meandering.enabled = true;

		commands.entity(actor_ref.0).insert((
			NpcIntelligence {
				idle_tether: Some(objective),
				engaged_tether: Some(objective),
				keep_tether_in_combat: true,
			},
			movement,
			meandering,
			PoiIntelligenceUser::new(PoiInterests::one(PATROL_KIND)),
			knowledge,
			PatrolPinSnapState::new(),
			PoiVisitState::default(),
			BossPursuit::default(),
		));

		// Spotted-facing and wish-facing both read [`PlayerYawOwner`] on the visual.
		for (visual, child_of) in &visuals {
			if child_of.parent() == actor_ref.0 {
				commands.entity(visual).insert(PlayerYawOwner::Wish);
			}
		}
	}
}

pub(crate) fn boss_movement(hull: LocomotionCapsule, position: Vec3) -> MovementIntelligence {
	let mut movement = MovementIntelligence::new(MovementObjective::Reach(MovementLocation::new(
		position,
		hull.radius.max(0.4),
	)));
	movement.ability.agent_radius = hull.radius.max(0.4);
	movement.ability.feet_below_origin = hull.half_height();
	movement.ability.eye_height = (hull.length + 2.0 * hull.radius) * 0.8;
	movement.ability.path_segment = (hull.radius * 2.0).max(encounter_meters(4.0));
	movement.ability.max_step = hull.radius.max(0.4);
	movement.ability.max_fall = hull.half_height().max(encounter_meters(1.2));
	movement.ability.candidate_budget.max_candidates = 8;
	movement.ability.candidate_budget.horizon = BOSS_TETHER_RADIUS * 2.0;
	movement
}

#[derive(Component, Default)]
pub(crate) struct BossPursuit {
	search: Option<(Vec3, usize)>,
	objective: Option<MovementObjective>,
}

/// Pursue actual sightings and investigate where sight or chain damage was
/// last encountered. The shared planner routes around cover and the tether
/// can reclaim movement even when perception and movement run at different rates.
pub(crate) fn drive_boss_pursuit(
	time: Res<Time>,
	enabled: Option<Res<EncounterTimeEnabled>>,
	mut actors: Query<
		(
			Entity,
			&GlobalTransform,
			&LocomotionCapsule,
			&SpottingUser,
			&CombatTargeting,
			&BossDefence,
			&TetherIntelligenceUser,
			&mut MovementIntelligence,
			&mut BossPursuit,
		),
		(Without<crate::sleep::BossRest>, Without<attacks::AttackRetired>),
	>,
	columns: Query<&GlobalTransform, With<BossColumn>>,
	mut commands: Commands,
) {
	const SEARCH_ANGLES: [f32; 5] = [0.0, 0.45, -0.45, 0.9, -0.9];
	let now = time.elapsed_secs();
	if enabled.as_ref().is_some_and(|enabled| !enabled.0) {
		return;
	}
	for (actor, pose, hull, spotting, targeting, defence, tether, mut movement, mut pursuit) in
		&mut actors
	{
		let Ok(column) = columns.get(tether.objective.subject()) else { continue };
		let anchor = column.translation();
		let position = pose.translation();
		let contact = targeting.best_contact();
		let seen = contact.filter(|contact| has_current_sight(spotting, contact.subject, now));
		let lead = seen
			.map(|contact| contact.position)
			.or_else(|| defence.chain_pressure(now))
			.or_else(|| contact.map(|contact| contact.position));
		let Some(lead) = lead else {
			if pursuit.objective.take() == Some(movement.objective) {
				movement.adopt_plan(Vec::new());
			}
			pursuit.search = None;
			continue;
		};

		let radial = lead.xz() - anchor.xz();
		let here = position.xz() - anchor.xz();
		let direction = radial.try_normalize().or_else(|| here.try_normalize()).unwrap_or(Vec2::X);
		let limit = BOSS_TETHER_RADIUS - hull.radius.max(0.4) - 0.2;
		let clearance = column_clearance(*hull);
		if tether.enabled && tether.remaining_work(position, anchor) > tether.added_radius {
			// Let the tether regain its clearance before offering another path.
			continue;
		}
		let entering_search = seen.is_none() && pursuit.search.is_none();
		let offset = if let Some(seen) = seen {
			pursuit.search = None;
			let approach = (seen.position.xz() - position.xz()).normalize_or_zero();
			let standoff = seen.position.xz() - approach * encounter_meters(10.0);
			if seen.position.xz().distance(position.xz()) <= encounter_meters(10.0)
				&& here.length() <= limit
			{
				here
			} else {
				let radial = standoff - anchor.xz();
				radial.try_normalize().unwrap_or(direction)
					* radial.length().clamp(clearance, limit)
			}
		} else {
			let old = pursuit.search;
			let owns_route = pursuit.objective == Some(movement.objective);
			// The planner's final step can have a wider arrival disk or use
			// an offset endpoint. Exhausting that owned plan completes this leg.
			let completed = movement.at_plan_end() && !movement.plan.is_empty();
			let (point, attempt) = pursuit.search.get_or_insert((lead, 0));
			if point.xz().distance_squared(lead.xz()) > 4.0 {
				(*point, *attempt) = (lead, 0);
			} else if old.is_some()
				&& owns_route
				&& (completed || movement.plan_failures_exhausted())
			{
				*attempt = (*attempt + 1) % SEARCH_ANGLES.len();
			}
			let radial = point.xz() - anchor.xz();
			let search_dir = radial.try_normalize().unwrap_or(direction);
			Vec2::from_angle(SEARCH_ANGLES[*attempt]).rotate(search_dir)
				* radial.length().clamp(clearance, limit)
		};
		let point = anchor.xz() + offset;
		// The last observation or impact may be elevated above the ground.
		// Seed the shared support probe in the mover's existing height band.
		let next = MovementObjective::Reach(MovementLocation::new(
			Vec3::new(point.x, position.y, point.y),
			0.3,
		));
		if entering_search
			|| pursuit.objective.is_none()
			|| movement.objective.needs_replan(
				next,
				ReplanThreshold {
					refresh_distance: 0.65,
					check_radius: true,
					check_vantage_weights: false,
				},
			) {
			if seen.is_none()
				|| pursuit.objective.is_none()
				|| next.location().contains_xz(position)
			{
				// A newly selected search leg cannot inherit an older route's
				// completion while it waits for a supported path.
				movement.adopt_plan(Vec::new());
			}
			movement.objective = next;
			pursuit.objective = Some(next);
			commands.entity(actor).try_insert(ReplanMovement);
		}
	}
}

/// Face the spotted combat contact. Uses [`CombatTargeting`] filled by the
/// existing spotting bridge — no new visibility.
fn orient_boss_toward_spotted_target(
	time: Res<Time>,
	actors: Query<
		(Option<&CombatTargeting>, &SpottingUser, &GlobalTransform),
		(With<BikanwardaRoot>, Without<crate::sleep::BossRest>),
	>,
	mut visuals: Query<
		(&ChildOf, &mut Transform, &mut CharacterHeading, Option<&mut PlayerYawOwner>),
		With<CharacterRoot>,
	>,
) {
	let amount = (time.delta_secs() * 5.0).clamp(0.0, 1.0);
	for (child_of, mut visual, mut heading, yaw_owner) in &mut visuals {
		let Ok((targeting, spotting, actor_gt)) = actors.get(child_of.parent()) else {
			continue;
		};
		let Some(contact) = targeting
			.and_then(CombatTargeting::best_contact)
			.filter(|contact| has_current_sight(spotting, contact.subject, time.elapsed_secs()))
		else {
			if let Some(mut yaw_owner) = yaw_owner {
				if *yaw_owner != PlayerYawOwner::Wish {
					*yaw_owner = PlayerYawOwner::Wish;
				}
			}
			continue;
		};
		if let Some(mut yaw_owner) = yaw_owner {
			if *yaw_owner != PlayerYawOwner::Look {
				*yaw_owner = PlayerYawOwner::Look;
			}
		}
		let to = contact.position - actor_gt.translation();
		let forward = Vec3::new(to.x, 0.0, to.z);
		if forward.length_squared() < 1e-4 {
			continue;
		}
		if !heading.would_turn_toward(&visual, forward) {
			continue;
		}
		let current = heading.facing(&visual);
		heading.set(&mut visual, current.slerp(forward.normalize(), amount));
	}
}

/// Body rotation is locked; facing lives on the visual. Keep rear chain
/// sockets on that yaw so the tether anchor stays behind the turned boss.
fn align_boss_chain_anchors(
	visuals: Query<(&Transform, &ChildOf), With<CharacterRoot>>,
	hulls: Query<&LocomotionCapsule, With<BikanwardaRoot>>,
	mut anchors: Query<(&BikanwardaChainAnchor, &ChildOf, &mut Transform), Without<CharacterRoot>>,
) {
	let mut facing: HashMap<Entity, Quat> = HashMap::new();
	for (transform, child) in &visuals {
		facing.entry(child.parent()).or_insert(transform.rotation);
	}
	for (anchor, child, mut transform) in &mut anchors {
		let actor = child.parent();
		let Ok(hull) = hulls.get(actor) else {
			continue;
		};
		let Some(rest) = BikanwardaAnchors::for_capsule(*hull).get(anchor.name).copied() else {
			continue;
		};
		let yaw = facing.get(&actor).copied().unwrap_or(Quat::IDENTITY);
		transform.rotation = yaw * rest.rotation;
		transform.translation = yaw * rest.translation;
	}
}

/// Test helper: install the shared motor / movement stack used by world NPCs.
///
/// Production installs these via the world intelligence plugin and [`PlayerPlugin`].
/// Outcome-only apps must not pull Avian spatial-query systems.
pub fn add_player_motor_plugins(app: &mut App) {
	if !app.is_plugin_added::<bevy::input::InputPlugin>() {
		app.add_plugins(bevy::input::InputPlugin);
	}
	if !app.is_plugin_added::<PlayerPlugin>() {
		app.add_plugins(PlayerPlugin);
	}
	if !app.is_plugin_added::<MovementIntelligencePlugin<AvianMovementSurface<'_, '_>>>() {
		app.add_plugins(MovementIntelligencePlugin::<AvianMovementSurface<'_, '_>>::default());
	}
	if !app.is_plugin_added::<FirearmIntelligencePlugin>() {
		app.add_plugins(FirearmIntelligencePlugin);
	}
	if !app.is_plugin_added::<MovementRealizationPlugin>() {
		app.add_plugins(MovementRealizationPlugin);
	}
}
