//! Avian reads world poses before every fixed step. Rebuilding the entire
//! render hierarchy here also visits thousands of animated bones. Update
//! only physics consumers and their ancestors in this pass. Bevy still
//! propagates the complete hierarchy in PostUpdate before extraction.
use avian3d::physics_transform::{PhysicsTransformConfig, PhysicsTransformSystems};
use avian3d::prelude::{Collider, Position, RayCaster, Rotation, ShapeCaster};
use bevy::prelude::*;

pub(super) fn configure(app: &mut App) {
	let mut config = app.world_mut().resource_mut::<PhysicsTransformConfig>();
	if !config.propagate_before_physics {
		return;
	}
	config.propagate_before_physics = false;
	app.add_systems(
		FixedPostUpdate,
		propagate_physics_poses.in_set(PhysicsTransformSystems::Propagate),
	);
}

type PhysicsPose =
	Or<(With<Position>, With<Rotation>, With<Collider>, With<RayCaster>, With<ShapeCaster>)>;

fn propagate_physics_poses(
	targets: Query<Entity, PhysicsPose>,
	mut nodes: Query<(&Transform, &mut GlobalTransform, Option<&ChildOf>)>,
	mut chain: Local<Vec<(Entity, Transform)>>,
) {
	'target: for target in &targets {
		chain.clear();
		let mut entity = target;
		let mut global = loop {
			let Ok((local, _, parent)) = nodes.get(entity) else {
				// Like Bevy, do not propagate across missing transforms.
				continue 'target;
			};
			let Some(parent) = parent else {
				break GlobalTransform::from(*local);
			};
			chain.push((entity, *local));
			entity = parent.parent();
		};

		// Root-first composition matches Bevy even for rotated non-uniform
		// scales. Write parents too, since Avian uses them during writeback.
		if let Ok((_, mut current, _)) = nodes.get_mut(entity) {
			current.set_if_neq(global);
		}
		for &(child, local) in chain.iter().rev() {
			global = global.mul_transform(local);
			if let Ok((_, mut current, _)) = nodes.get_mut(child) {
				current.set_if_neq(global);
			}
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use avian3d::prelude::{PhysicsPlugins, RigidBody};

	#[test]
	fn fixed_pose_matches_full_propagation_after_move_and_reparent() {
		let mut app = App::new();
		app.add_plugins(TransformPlugin);
		app.add_systems(FixedPostUpdate, propagate_physics_poses);
		let world = app.world_mut();
		let root = world
			.spawn(
				Transform::from_xyz(72000., 31., 700.)
					.with_scale(Vec3::new(1., 3., 2.))
					.with_rotation(Quat::from_rotation_z(0.3)),
			)
			.id();
		let parent = world
			.spawn((
				Transform::from_xyz(4., 1., 2.).with_rotation(Quat::from_rotation_x(0.8)),
				ChildOf(root),
			))
			.id();
		let shape = world
			.spawn((Transform::from_xyz(1., 2., 0.), Collider::sphere(1.), ChildOf(parent)))
			.id();
		let visual = world.spawn((Transform::from_xyz(1., 3., 0.), ChildOf(parent))).id();
		let cast = world
			.spawn((Transform::from_xyz(0., 2., 0.), RayCaster::default(), ChildOf(parent)))
			.id();
		for step in 0..4 {
			match step {
				1 => world.get_mut::<Transform>(root).unwrap().translation.x += 8.,
				2 => {
					world.entity_mut(cast).insert(ChildOf(root));
				}
				3 => {
					world.entity_mut(shape).remove::<ChildOf>();
				}
				_ => (),
			}
			let pose = |world: &World, e| *world.get::<GlobalTransform>(e).unwrap();
			let old_visual = pose(world, visual);
			world.run_schedule(FixedPostUpdate);
			assert_eq!(pose(world, visual), old_visual);
			let fixed = [root, parent, shape, cast].map(|e| pose(world, e));
			world.run_schedule(PostUpdate);
			assert_eq!(fixed, [root, parent, shape, cast].map(|e| pose(world, e)));
			if step == 0 {
				assert_ne!(pose(world, visual), old_visual);
			}
		}
	}

	#[test]
	fn avian_reads_moved_parent_before_stepping_without_a_render_frame() {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, TransformPlugin, PhysicsPlugins::default()));
		configure(&mut app);
		app.finish();
		app.cleanup();
		let world = app.world_mut();
		world.resource_mut::<Time>().advance_by(std::time::Duration::from_millis(16));
		let parent = world.spawn(Transform::from_xyz(2., 0., 0.)).id();
		let body = world
			.spawn((RigidBody::Static, Transform::from_xyz(3., 0., 0.), ChildOf(parent)))
			.id();
		world.run_schedule(FixedPostUpdate);
		world.get_mut::<Transform>(parent).unwrap().translation.y = 10.;
		world.run_schedule(FixedPostUpdate);
		assert_eq!(world.get::<Position>(body).unwrap().0, Vec3::new(5., 10., 0.));
	}
}
