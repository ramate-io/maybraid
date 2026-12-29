//! Pose-only updates. No tree descriptor rebuild, reparenting or collider swap.
use super::*;
use crate::tree_field::ownership::GroveOwner;
use vegetation_tree_field::{GroveId, TreeGrove, TreePoses};

/// Fell is for a loaded tree (for example a melee hit). Destroy also works
/// while neither layer is loaded. Both use the procedural identity.
#[derive(Message, Clone, Copy, Debug)]
pub enum TreeAction {
	Fell { key: TreeKey, angular_velocity: Vec3 },
	Destroy(TreeKey),
}
#[derive(Component)]
pub(super) struct Falling;

pub(super) fn actions(
	mut commands: Commands,
	mut forest: ResMut<ForestPhysics>,
	mut events: MessageReader<TreeAction>,
	falling: Query<(Entity, &TreeKey, &Transform, Has<Sleeping>), With<Falling>>,
) {
	for (entity, &key, transform, sleeping) in &falling {
		let Some(body) = forest.bodies.get(&key) else { continue };
		let pose = TreePose {
			rotation: transform.rotation,
			translation: transform.translation - body.root,
			destroyed: false,
		};
		if forest.changes.insert(key, pose) != Some(pose) {
			forest.rays.set_pose(key, pose.translation, pose.rotation);
		}
		if sleeping {
			commands
				.entity(entity)
				.remove::<(Falling, TransformInterpolation, Sleeping)>()
				.insert((RigidBody::Static, PhysicsInteractionLayer::fixed_layers()));
		}
	}
	for &event in events.read() {
		match event {
			TreeAction::Fell { key, angular_velocity } => {
				let Some(body) = forest.bodies.get(&key) else { continue };
				if !angular_velocity.is_finite() || falling.contains(body.entity) {
					continue;
				}
				commands.entity(body.entity).insert((
					Falling,
					RigidBody::Dynamic,
					TransformInterpolation,
					AngularVelocity(angular_velocity),
					PhysicsInteractionLayer::animated_layers(),
				));
			}
			TreeAction::Destroy(key) => {
				if let Some(body) = forest.bodies.remove(&key) {
					commands.entity(body.entity).try_despawn();
				}
				forest.rays.exclude(key, true);
				forest.changes.insert(key, TreePose { destroyed: true, ..default() });
			}
		}
	}
}

#[derive(Default)]
pub(super) struct Owners {
	active: HashMap<Id, Entity>,
	reverse: HashMap<Entity, Id>,
	sent: HashMap<TreeKey, TreePose>,
}

// Track only admissions and retirements. In the ordinary standing forest
// the sparse change map is empty, regardless of the number of loaded trees.
pub(super) fn publish(
	mut removed: RemovedComponents<TreeGrove>,
	added: Query<Entity, Added<TreeGrove>>,
	parents: Query<&ChildOf>,
	owners: Query<&GroveOwner>,
	forest: Res<ForestPhysics>,
	mut cache: Local<Owners>,
	mut poses: ResMut<TreePoses>,
) {
	for entity in removed.read() {
		if let Some(id) = cache.reverse.remove(&entity) {
			if cache.active.get(&id) == Some(&entity) {
				cache.active.remove(&id);
			}
		}
	}
	if forest.changes.is_empty() {
		cache.sent.clear();
	}
	for entity in &added {
		let Some(owner) =
			parents.iter_ancestors::<ChildOf>(entity).find_map(|e| owners.get(e).ok())
		else {
			continue;
		};
		cache.active.insert(owner.id, entity);
		cache.reverse.insert(entity, owner.id);
		cache.sent.retain(|key, _| key.grove != owner.id);
	}
	for (&key, &pose) in &forest.changes {
		if cache.sent.get(&key) == Some(&pose) {
			continue;
		}
		if let Some(&entity) = cache.active.get(&key.grove) {
			poses.set(GroveId::from_entity(entity), key.plant, pose);
			cache.sent.insert(key, pose);
		}
	}
}
