//! Rockadder block shockwave and Cosimo launch flare.

use crate::wavefront::Fronts;

use avian3d::prelude::{
	Collider, Gravity, GravityScale, LinearVelocity, SpatialQuery, SpatialQueryFilter,
};
use damage::HitPayload;
use lod_avian::PhysicsInteractionLayer;
use player::{JumpPhase, Jumping};
use projectiles::{ProjectileContact, ProjectileSource};

use bevy::prelude::*;

use crate::user::SkillMapUser;
use crate::{skill_map_dispatch_ready, SkillKind, SkillMapEnabled, SkillMapEvent};

pub const ROCKADDER_RADIUS: f32 = 20.0;
pub const ROCKADDER_DAMAGE: f32 = 32.0;
pub const ROCKADDER_SECS: f32 = 0.7;
pub const COSIMO_LAUNCH_HEIGHT: f32 = 40.0;
pub const COSIMO_BURST_RADIUS: f32 = 10.0;
pub const COSIMO_BURST_DAMAGE: f32 = 28.0;
pub const COSIMO_BURST_SECS: f32 = 0.45;
const DEFAULT_GRAVITY: f32 = 9.81;
const DEFAULT_GRAVITY_SCALE: f32 = 1.25;
const FEET_DROP: f32 = 0.9;

#[derive(Component)]
pub(crate) struct ExpandingBurst {
	age: f32,
	max_age: f32,
	max_radius: f32,

	contacted: Vec<Entity>,
}

/// Upward speed that reaches `height` under constant gravity.
pub fn launch_vy(height: f32, gravity_scale: f32) -> f32 {
	(2.0 * DEFAULT_GRAVITY * gravity_scale.max(0.05) * height).sqrt()
}

fn gravity_scale(scale: Option<&GravityScale>, gravity: Option<&Gravity>) -> f32 {
	let g = gravity.map(|gravity| gravity.0.length()).unwrap_or(DEFAULT_GRAVITY);
	let scale = scale.map(|scale| scale.0).unwrap_or(DEFAULT_GRAVITY_SCALE);
	scale * (g / DEFAULT_GRAVITY)
}

pub fn dispatch_rockadders(
	mut commands: Commands,
	enabled: Res<SkillMapEnabled>,
	time: Res<Time>,
	fronts: Res<Fronts>,
	mut events: MessageReader<SkillMapEvent>,
	users: Query<(Entity, &GlobalTransform), With<SkillMapUser>>,
) {
	if !skill_map_dispatch_ready(&enabled, &mut events) {
		return;
	}
	for event in events.read() {
		let SkillMapEvent::Claim { user, kind: SkillKind::Rockadder } = *event else {
			continue;
		};
		let Ok((player, transform)) = users.get(user) else {
			continue;
		};
		let origin = transform.translation() - Vec3::Y * FEET_DROP;
		fronts.quake(&mut commands, &time, origin);
		spawn_burst(
			&mut commands,
			player,
			origin,
			"rockadder-burst",
			ROCKADDER_RADIUS,
			ROCKADDER_SECS,
			ROCKADDER_DAMAGE,
		);
	}
}

pub fn dispatch_cosmos(
	mut commands: Commands,
	enabled: Res<SkillMapEnabled>,
	time: Res<Time>,
	fronts: Res<Fronts>,
	gravity: Option<Res<Gravity>>,
	mut events: MessageReader<SkillMapEvent>,
	users: Query<(Entity, &GlobalTransform, Option<&GravityScale>), With<SkillMapUser>>,
	mut velocities: Query<&mut LinearVelocity>,
) {
	if !skill_map_dispatch_ready(&enabled, &mut events) {
		return;
	}
	let gravity = gravity.as_deref();
	for event in events.read() {
		let SkillMapEvent::Claim { user, kind: SkillKind::Cosimo } = *event else {
			continue;
		};
		let Ok((player, transform, scale)) = users.get(user) else {
			continue;
		};
		let vy = launch_vy(COSIMO_LAUNCH_HEIGHT, gravity_scale(scale, gravity));
		if let Ok(mut velocity) = velocities.get_mut(player) {
			velocity.y = vy;
		}
		commands.entity(player).insert(Jumping {
			phase: JumpPhase::Air,
			left_ground: false,
			leaping: true,
			phase_elapsed: 0.0,
			launch_vy: vy,
		});
		let origin = transform.translation() - Vec3::Y * FEET_DROP;
		fronts.launch(&mut commands, &time, origin);
		spawn_burst(
			&mut commands,
			player,
			origin,
			"cosimo-flare",
			COSIMO_BURST_RADIUS,
			COSIMO_BURST_SECS,
			COSIMO_BURST_DAMAGE,
		);
	}
}

fn spawn_burst(
	commands: &mut Commands,
	source: Entity,
	origin: Vec3,
	name: &'static str,
	max_radius: f32,
	max_age: f32,
	damage: f32,
) {
	commands.spawn((
		Name::new(name),
		ExpandingBurst { age: 0.0, max_age, max_radius, contacted: Vec::new() },
		Transform::from_translation(origin),
		Visibility::default(),
		ProjectileSource(source),
		HitPayload { amount: damage },
	));
}

pub fn contact_bursts(
	time: Res<Time>,
	mut commands: Commands,
	spatial: SpatialQuery,
	mut contacts: MessageWriter<ProjectileContact>,
	mut bursts: Query<(Entity, &Transform, &mut ExpandingBurst, &ProjectileSource)>,
) {
	for (entity, transform, mut burst, source) in &mut bursts {
		burst.age += time.delta_secs();
		let t = (burst.age / burst.max_age.max(1e-3)).clamp(0.0, 1.0);
		let radius = (burst.max_radius * t).max(0.2);
		let filter = SpatialQueryFilter::from_mask([
			PhysicsInteractionLayer::Fixed,
			PhysicsInteractionLayer::Animated,
		])
		.with_excluded_entities([entity, source.0]);
		let hits = spatial.shape_intersections(
			&Collider::sphere(radius),
			transform.translation,
			transform.rotation,
			&filter,
		);
		for target in hits {
			if target == entity || target == source.0 {
				continue;
			}
			if burst.contacted.contains(&target) {
				continue;
			}
			burst.contacted.push(target);
			contacts.write(ProjectileContact {
				projectile: entity,
				source: Some(source.0),
				target,
				point: transform.translation,
				normal: Vec3::Y,
			});
		}
		if burst.age >= burst.max_age {
			commands.entity(entity).despawn();
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn launch_clears_forty_meters_under_player_gravity() {
		let vy = launch_vy(COSIMO_LAUNCH_HEIGHT, DEFAULT_GRAVITY_SCALE);
		let height = vy * vy / (2.0 * DEFAULT_GRAVITY * DEFAULT_GRAVITY_SCALE);
		assert!((height - COSIMO_LAUNCH_HEIGHT).abs() < 1e-3);
		assert!(vy > 30.0);
	}

	#[test]
	fn burst_radii_match_the_brief() {
		assert!((ROCKADDER_RADIUS - 20.0).abs() < 1e-5);
		assert!((COSIMO_BURST_RADIUS - 10.0).abs() < 1e-5);
		assert!(ROCKADDER_DAMAGE > 0.0 && COSIMO_BURST_DAMAGE > 0.0);
	}
}
