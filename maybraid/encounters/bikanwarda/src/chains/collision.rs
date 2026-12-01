//! Per-link capsule collision for chains ([#1126](https://github.com/ramate-io/maybraid/issues/1126)).
//!
//! Provides stable collision identity for damage routing. Each link gets one capsule collider
//! with a `ChainLinkId` component. Hits on these colliders remount to the chain root's Health
//! via the existing `Health::entity_or_parent` mechanism.

use avian3d::prelude::*;
use bevy::prelude::*;
use lod_avian::PhysicsInteractionLayer;

use crate::tether::FollowChainTangent;

use super::motion::ChainRoot;

/// Stable per-link collision identity.
///
/// This component lives on each capsule collider entity. The link_id indexes into
/// the chain material's `link_damage[32]` array.
#[derive(Component, Clone, Copy, Debug, PartialEq, Eq)]
pub struct ChainLinkId {
	/// Link index (0-based). Matches vertex color R in the skinned mesh.
	pub link_id: u8,
	/// The chain root entity this link belongs to.
	pub chain_root: Entity,
}

/// Configuration for spawning chain capsule colliders.
#[derive(Clone, Copy, Debug)]
pub struct ChainColliderConfig {
	/// Capsule radius (should match or slightly exceed the visual tube radius).
	pub radius: f32,
	/// Capsule half-length along the link.
	pub half_length: f32,
}

impl Default for ChainColliderConfig {
	fn default() -> Self {
		// Defaults that roughly match the visual chain from skinned.rs
		Self { radius: 0.052, half_length: 0.08 }
	}
}

/// Spawn capsule colliders for a chain's joints.
///
/// Each link gets one capsule collider as a child of the chain root (not parented to individual
/// joints, to simplify cleanup). The capsules follow joint positions via a sync system.
///
/// Returns the spawned collider entities.
pub fn spawn_chain_colliders(
	commands: &mut Commands,
	chain_root: Entity,
	joint_entities: &[Entity],
	config: ChainColliderConfig,
) -> Vec<Entity> {
	let mut collider_entities = Vec::new();

	for (link_id, &_joint) in joint_entities.iter().enumerate() {
		let collider = Collider::capsule(config.radius, config.half_length * 2.0);

		let entity = commands
			.spawn((
				Name::new(format!("chain-link-{link_id}")),
				Transform::IDENTITY,
				GlobalTransform::default(),
				Visibility::default(),
				RigidBody::Static,
				collider,
				// Query-only collision (no physics forces)
				Sensor,
				// Fixed interaction layer (attacks and projectiles hit this)
				PhysicsInteractionLayer::fixed_layers(),
				// Stable link identity for damage routing
				ChainLinkId { link_id: link_id as u8, chain_root },
				// Generic marker so contacts_to_hits leaves this for the coalescer
				damage::ChainSegment,
				// Parent to the root, not individual joints, for simpler cleanup
				ChildOf(chain_root),
			))
			.id();

		collider_entities.push(entity);
	}

	collider_entities
}

/// Match the collision links to the driving joints after chain motion.
pub(crate) fn sync_chain_colliders(
	chains: Query<(&ChainRoot, Has<FollowChainTangent>)>,
	joints: Query<&Transform, Without<ChainLinkId>>,
	mut colliders: Query<(&ChainLinkId, &mut Transform, Option<&mut Collider>)>,
) {
	for (id, mut transform, collider) in &mut colliders {
		let Ok((root, follows_span)) = chains.get(id.chain_root) else { continue };
		let i = usize::from(id.link_id);
		let Some(&joint) = root.joint_entities.get(i) else { continue };
		let Ok(joint) = joints.get(joint) else { continue };
		if !follows_span {
			transform.translation = joint.translation;
			transform.rotation = joint.rotation;
			continue;
		}

		// The tube assigns each link the half-spans on either side of its joint.
		let previous = root.joint_entities[i.saturating_sub(1)];
		let next = root.joint_entities[(i + 1).min(root.joint_entities.len() - 1)];
		let Ok([previous, next]) = joints.get_many([previous, next]) else { continue };
		let start = joint.translation.midpoint(previous.translation);
		let end = joint.translation.midpoint(next.translation);
		let axis = end - start;
		let length = axis.length();
		transform.translation = start.midpoint(end);
		transform.rotation =
			Quat::from_rotation_arc(Vec3::Y, axis.normalize_or(joint.rotation * Vec3::Y));
		let Some(mut collider) = collider else { continue };
		if let Some(capsule) = collider.shape().as_capsule() {
			if (capsule.height() - length).abs() > 0.02 {
				*collider = Collider::capsule(capsule.radius, length.max(0.01));
			}
		}
	}
}

/// Retire colliders for a released/broken chain.
///
/// This despawns all collider entities associated with a chain root.
pub fn retire_chain_colliders(commands: &mut Commands, colliders: Vec<Entity>) {
	for entity in colliders {
		commands.entity(entity).try_despawn();
	}
}

/// Automatically retire colliders when chains are released.
///
/// Runs in PostUpdate to despawn colliders for any chain marked with `ReleasedChain`.
pub fn retire_released_chain_colliders(
	mut commands: Commands,
	released_chains: Query<
		Entity,
		(With<super::motion::ChainRoot>, With<super::motion::ReleasedChain>),
	>,
	colliders: Query<(Entity, &ChainLinkId)>,
) {
	for chain_root in &released_chains {
		// Find and despawn all colliders for this chain
		for (collider_entity, link_id) in &colliders {
			if link_id.chain_root == chain_root {
				commands.entity(collider_entity).try_despawn();
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use bevy::ecs::system::RunSystemOnce;

	use super::*;

	#[test]
	fn chain_link_id_stores_link_and_root() {
		let root = Entity::from_bits(123);
		let id = ChainLinkId { link_id: 5, chain_root: root };

		assert_eq!(id.link_id, 5);
		assert_eq!(id.chain_root, root);
	}

	#[test]
	fn spawn_chain_colliders_creates_one_per_joint() {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);

		let root = app
			.world_mut()
			.spawn((ChainRoot { link_count: 3, rest_length_m: 2.0, joint_entities: Vec::new() },))
			.id();
		let joints = vec![
			app.world_mut().spawn(Transform::default()).id(),
			app.world_mut().spawn(Transform::default()).id(),
			app.world_mut().spawn(Transform::default()).id(),
		];

		let config = ChainColliderConfig::default();
		let colliders = app
			.world_mut()
			.run_system_once(move |mut commands: Commands| {
				spawn_chain_colliders(&mut commands, root, &joints, config)
			})
			.unwrap();

		assert_eq!(colliders.len(), 3);

		// Verify each collider has correct link id and the generic chain marker
		for (i, entity) in colliders.iter().enumerate() {
			let link_id = app.world().get::<ChainLinkId>(*entity).unwrap();
			assert_eq!(link_id.link_id, i as u8);
			assert_eq!(link_id.chain_root, root);
			assert!(
				app.world().get::<damage::ChainSegment>(*entity).is_some(),
				"chain capsules must carry ChainSegment so contacts_to_hits skips them"
			);
		}
	}

	#[test]
	fn collider_config_defaults_match_visual_scale() {
		let config = ChainColliderConfig::default();
		// Should be close to the tube_radius from skinned.rs (0.052)
		assert!((config.radius - 0.052).abs() < 1e-5);
	}
}
