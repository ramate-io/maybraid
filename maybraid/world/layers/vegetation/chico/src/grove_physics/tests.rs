use super::*;
use vegetation_groves::{palm_shade::PalmShadeCell, GroveCellVariant, GroveExtent, PalmShade};

fn fixture() -> (App, Plants, Entity) {
	let sites = [10., 18.]
		.map(|x| GroveCellVariant::new(PalmShadeCell::TowerWaialeaPalm, Vec3::new(x, 0., 20.), 1.));
	let grove = PalmShade::from_placements(
		&sites,
		Default::default(),
		&GroveExtent::new(Vec3::ZERO, Vec3::new(100., 1., 100.)),
		4,
	);
	let plants: Plants = grove.gpu_authored_plants().into();
	assert_eq!(plants.len(), 2);
	let mut forest = ForestPhysics::new(Entity::PLACEHOLDER);
	forest.register(Id::Universal, &plants);
	let mut app = App::new();
	app.insert_resource(forest)
		.init_resource::<GrovePhysicsStats>()
		.add_message::<TreeAction>()
		.add_systems(Update, (motion::actions, admit).chain());
	let actor = app.world_mut().spawn((Transform::from_xyz(10., 0., 20.), GroveActor)).id();
	(app, plants, actor)
}
fn move_to(app: &mut App, entity: Entity, x: f32) {
	app.world_mut().entity_mut(entity).insert(Transform::from_xyz(x, 0., 20.));
	app.update();
}
fn key(p: &AuthoredGrovePlant) -> TreeKey {
	TreeKey { grove: Id::Universal, plant: p.stable_id() }
}
fn count(app: &App) -> usize {
	app.world().resource::<GrovePhysicsStats>().bodies
}

#[test]
fn offscreen_actor_needs_no_visual_owner_and_releases_bodies() {
	let (mut app, plants, actor) = fixture();
	move_to(&mut app, actor, 850.);
	assert_eq!(count(&app), 0);
	move_to(&mut app, actor, 10.);
	assert_eq!(count(&app), 2);
	let first = app.world().resource::<ForestPhysics>().bodies[&key(&plants[0])].entity;
	assert!(app.world().get::<ChildOf>(first).is_none());
	assert_eq!(app.world().get::<RigidBody>(first), Some(&RigidBody::Static));
	assert!(app.world().get::<Collider>(first).is_some());
	move_to(&mut app, actor, 42.);
	assert_eq!(app.world().resource::<ForestPhysics>().bodies[&key(&plants[0])].entity, first);
	app.world_mut().entity_mut(first).insert(PinTree);
	move_to(&mut app, actor, 850.);
	assert_eq!(count(&app), 1);
	app.world_mut().entity_mut(first).remove::<PinTree>();
	app.update();
	assert_eq!(count(&app), 0);
	move_to(&mut app, actor, 10.);
	assert_eq!(count(&app), 2);
	assert_ne!(app.world().resource::<ForestPhysics>().bodies[&key(&plants[0])].entity, first);
}

#[test]
fn two_falls_survive_retirement_and_settle_without_rebuilding_the_grove() {
	let (mut app, plants, actor) = fixture();
	app.update();
	let keys = [key(&plants[0]), key(&plants[1])];
	let entities = keys.map(|k| app.world().resource::<ForestPhysics>().bodies[&k].entity);
	for key in keys {
		app.world_mut()
			.write_message(TreeAction::Fell { key, angular_velocity: Vec3::Z });
	}
	move_to(&mut app, actor, 850.);
	assert_eq!(count(&app), 2);
	for entity in entities {
		assert_eq!(app.world().get::<RigidBody>(entity), Some(&RigidBody::Dynamic));
	}
	let rotation = Quat::from_rotation_z(1.4);
	app.world_mut()
		.entity_mut(entities[0])
		.insert((Transform::from_xyz(10., 1., 20.).with_rotation(rotation), Sleeping));
	app.world_mut().write_message(TreeAction::Destroy(keys[1]));
	app.update();
	assert_eq!(count(&app), 0);
	{
		let mut forest = app.world_mut().resource_mut::<ForestPhysics>();
		forest.retain_sources(&HashSet::new());
		forest.register(Id::Universal, &plants);
	}
	move_to(&mut app, actor, 10.);
	assert_eq!(count(&app), 1);
	let forest = app.world().resource::<ForestPhysics>();
	let settled = forest.bodies[&keys[0]].entity;
	assert_eq!(app.world().get::<Transform>(settled).map(|t| t.rotation), Some(rotation));
	assert_eq!(app.world().get::<RigidBody>(settled), Some(&RigidBody::Static));
	app.world_mut().write_message(TreeAction::Destroy(keys[0]));
	app.update();
	assert_eq!(count(&app), 0);
	move_to(&mut app, actor, 850.);
	move_to(&mut app, actor, 10.);
	assert_eq!(count(&app), 0);
}

#[test]
fn avian_rotates_one_tree_in_place_and_preserves_neighbor_identity() -> anyhow::Result<()> {
	let (mut app, plants, _) = fixture();
	app.add_plugins((
		MinimalPlugins,
		TransformPlugin,
		PhysicsPlugins::default(),
		bevy::asset::AssetPlugin::default(),
		bevy::mesh::MeshPlugin,
	));
	app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
		std::time::Duration::from_secs_f32(1.0 / 60.0),
	));
	app.finish();
	app.update();
	app.update();
	let keys = [key(&plants[0]), key(&plants[1])];
	let bodies =
		|app: &App| keys.map(|k| app.world().resource::<ForestPhysics>().bodies[&k].entity);
	let initial = bodies(&app);
	let shape = |app: &App| {
		app.world()
			.get::<Collider>(initial[0])
			.map(|c| c.shape().0.clone())
			.ok_or_else(|| anyhow::anyhow!("missing tree compound"))
	};
	let original = shape(&app)?;
	app.world_mut()
		.write_message(TreeAction::Fell { key: keys[0], angular_velocity: Vec3::Z });
	for _ in 0..12 {
		app.update();
	}
	assert_eq!(initial, bodies(&app));
	assert!(Arc::ptr_eq(&original, &shape(&app)?));
	let forest = app.world().resource::<ForestPhysics>();
	let pose = forest.changes.get(&keys[0]).ok_or_else(|| anyhow::anyhow!("no falling pose"))?;
	assert!(pose.rotation.angle_between(Quat::IDENTITY) > 0.01);
	assert!(!forest.changes.contains_key(&keys[1]));
	assert_eq!(app.world().get::<RigidBody>(initial[1]), Some(&RigidBody::Static));
	Ok(())
}
