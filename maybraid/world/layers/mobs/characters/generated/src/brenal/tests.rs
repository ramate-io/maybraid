use super::*;
use crate::{CharacterBrains, CharacterBuild, CharacterInventory, MobCharacter};
use avian3d::prelude::{Collider, RigidBody};
use bevy::time::TimeUpdateStrategy;

fn fixture() -> App {
	let mut app = App::new();
	app.add_plugins((MinimalPlugins, AssetPlugin::default()))
		.insert_resource(TimeUpdateStrategy::ManualDuration(std::time::Duration::from_millis(20)))
		.init_asset::<Mesh>()
		.init_asset::<Coat>()
		.init_asset::<ShaderBuffer>()
		.insert_resource(BrenalMode::Packed)
		.init_resource::<Pages>()
		.init_resource::<PatchClock>()
		.init_resource::<PatchStats>()
		.add_message::<PackImpulse>()
		.add_systems(Update, crate::scene::materialize_character_scenes)
		.add_systems(FixedLast, (advance, step).chain())
		.add_systems(PostUpdate, publish);
	app
}

fn member(app: &mut App, slot: u16, x: f32) -> Entity {
	member_of(app, slot, x, CharacterSpecies::Brenal)
}

fn member_of(app: &mut App, slot: u16, x: f32, species: CharacterSpecies) -> Entity {
	let recipe = MobCharacter {
		num: x,
		build: CharacterBuild::Base,
		species,
		inventory: CharacterInventory::Empty,
		brains: CharacterBrains::PackHunter,
	}
	.scene_recipe();
	app.world_mut()
		.spawn((
			recipe,
			Transform::from_xyz(x, 1., 0.),
			MobId(17),
			MobSlot(slot),
			Grounded,
			LinearVelocity::ZERO,
		))
		.id()
}

fn page(app: &App) -> &Page {
	&app.world().resource::<Pages>().active[&(MobId(17), 0)]
}

#[test]
fn rendered_slots_follow_bodies_across_modes_and_clear_on_retirement() {
	let mut app = fixture();
	let a = member(&mut app, 0, 0.);
	let b = member(&mut app, 1, 2.);
	let c = member(&mut app, 2, 4.);
	app.update();
	assert_eq!(page(&app).mask, 7);
	let buffer = page(&app).buffer.id();
	let draw = page(&app).draws[0];
	for body in [a, b, c] {
		assert_eq!(app.world().get::<RigidBody>(body), Some(&RigidBody::Dynamic));
		assert!(app.world().get::<Collider>(body).is_some());
		assert!(app.world().get::<player::CharacterController>(body).is_some());
		assert!(app.world().get::<characters::HitCapsule>(body).is_some());
	}
	app.world_mut().get_mut::<Transform>(b).unwrap().translation.x += 0.15;
	app.world_mut().get_mut::<Health>(c).unwrap().current -= 5.;
	app.update();
	let p = page(&app);
	assert_eq!(p.draws, [draw]);
	assert_eq!(p.records[0][0].x, 0.);
	assert_eq!(p.records[0][1].w, 0.);
	assert_eq!(p.records[1][0].x, 2.15);
	assert!(p.records[1][1].w > 0.);
	assert_eq!(p.records[2][3].w, 1.);
	app.insert_resource(BrenalMode::Individual);
	app.update();
	assert_eq!(page(&app).draws.len(), 3);
	assert!(app.world().get_entity(draw).is_err());
	assert_eq!(page(&app).buffer.id(), buffer);
	app.world_mut().despawn(c);
	app.insert_resource(BrenalMode::Packed);
	app.update();
	assert_eq!(page(&app).mask, 3);
	assert_eq!(page(&app).records[2], [Vec4::ZERO; WORDS]);
	let replacement = member(&mut app, 2, 7.);
	app.update();
	assert_eq!(page(&app).records[2][3].w, 0.);
	assert_eq!(page(&app).records[2][0].x, 7.);
	assert_eq!(page(&app).buffer.id(), buffer);
	for body in [a, b, replacement] {
		app.world_mut().despawn(body);
	}
	app.update();
	assert!(app.world().resource::<Pages>().active.is_empty());
	let mut draws = app.world_mut().query::<&Mesh3d>();
	assert_eq!(draws.iter(app.world()).count(), 0);
}

#[test]
fn spatial_response_checks_age_incarnation_and_falloff() {
	let e = PackImpulse { tick: 10, center: Vec3::ZERO, radius: 4., strength: 0.8 };
	assert_eq!(e.response(11, 3, Vec3::ZERO), 0.8);
	assert_eq!(e.response(11, 3, Vec3::X * 2.), 0.4);
	assert_eq!(e.response(11, 3, Vec3::X * 5.), 0.);
	assert_eq!(e.response(11, 11, Vec3::ZERO), 0.);
	assert_eq!(e.response(11, 10, Vec3::ZERO), 0.);
	assert_eq!(e.response(9, 1, Vec3::ZERO), 0.);
	assert_eq!(e.response(13, 1, Vec3::ZERO), 0.);
}

#[test]
fn hysteresis_keeps_draws_stable_around_both_boundaries() {
	let mode = BrenalMode::Adaptive;
	assert_eq!(tier(mode, None, 7.), Tier::Single);
	assert_eq!(tier(mode, Some(Tier::Single), 14.), Tier::Single);
	assert_eq!(tier(mode, Some(Tier::Near), 14.), Tier::Near);
	assert_eq!(tier(mode, Some(Tier::Near), 57.), Tier::Far);
	assert_eq!(tier(mode, Some(Tier::Far), 52.), Tier::Far);
	assert_eq!(tier(mode, Some(Tier::Far), 47.), Tier::Near);
}

#[test]
fn adaptive_switch_preserves_support_and_the_same_avian_body() {
	let mut app = fixture();
	let id = member(&mut app, 0, 0.);
	app.insert_resource(BrenalMode::Adaptive);
	let camera = app.world_mut().spawn((Camera3d::default(), GlobalTransform::IDENTITY)).id();
	app.update();
	let original = page(&app).buffer.id();
	let root = *app.world().get::<Transform>(id).unwrap();
	let hull = *app.world().get::<LocomotionCapsule>(id).unwrap();
	let normal = Vec3::new(0., 0.8, 0.6);
	app.world_mut().entity_mut(id).insert(WalkableGround { normal });
	for (z, expected) in
		[(5., Tier::Single), (20., Tier::Near), (80., Tier::Far), (5., Tier::Single)]
	{
		app.world_mut().entity_mut(camera).insert(GlobalTransform::from_xyz(0., 0., z));
		app.update();
		let p = page(&app);
		assert_eq!(p.tier, Some(expected));
		assert_eq!(p.buffer.id(), original);
		assert_eq!(p.records[0][3].truncate(), normal);
		let feet =
			root.translation - Vec3::Y * (hull.half_height() - hull.radius) - normal * hull.radius;
		assert!(p.records[0][0].truncate().abs_diff_eq(feet, 0.0001));
		assert_eq!(app.world().get::<Transform>(id), Some(&root));
	}
}

#[test]
fn parallel_crowd_hits_match_avian_when_support_changes() {
	use avian3d::prelude::{PhysicsPlugins, ShapeCaster, ShapeHits};
	use std::time::Duration;
	let mut app = App::new();
	app.add_plugins((
		MinimalPlugins,
		TransformPlugin,
		PhysicsPlugins::default(),
		AssetPlugin::default(),
		bevy::mesh::MeshPlugin,
	));
	ground::install(&mut app);
	app.finish();
	let tick = app.world().resource::<Time<Fixed>>().timestep();
	app.insert_resource(TimeUpdateStrategy::ManualDuration(tick * 3));
	let floor = app
		.world_mut()
		.spawn((
			RigidBody::Static,
			Collider::cuboid(30., 0.2, 12.),
			Transform::from_xyz(0., -0.1, 0.).with_rotation(Quat::from_rotation_x(0.08)),
		))
		.id();
	let cast = || {
		ShapeCaster::new(Collider::capsule(0.25, 0.5), Vec3::ZERO, Quat::IDENTITY, Dir3::NEG_Y)
			.with_max_distance(0.45)
	};
	let mut pairs = Vec::new();
	for i in 0..64 {
		let pose = Transform::from_xyz(i as f32 * 0.1, 0.65, 0.);
		let control = app.world_mut().spawn((pose, cast())).id();
		let hunter = app.world_mut().spawn((pose, cast(), ground::CrowdCast::default())).id();
		pairs.push((control, hunter));
	}
	let check = |app: &App, supported: bool| {
		for &(control, hunter) in &pairs {
			let reference = app.world().get::<ShapeHits>(control).unwrap();
			assert_eq!(!reference.is_empty(), supported);
			assert_eq!(app.world().get::<ShapeHits>(hunter), Some(reference));
			assert!(app.world().get::<ShapeCaster>(hunter).unwrap().enabled);
		}
	};
	app.update();
	app.update();
	check(&app, true);
	app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::ZERO));
	app.update();
	check(&app, true);
	app.insert_resource(TimeUpdateStrategy::ManualDuration(tick));
	app.world_mut().despawn(floor);
	app.update();
	check(&app, false);
	app.world_mut().spawn((
		RigidBody::Static,
		Collider::cuboid(30., 0.2, 12.),
		Transform::from_xyz(0., -0.1, 0.),
	));
	app.update();
	check(&app, true);
	// A disabled probe must stay disabled. Multi-hit probes keep Avian's
	// own traversal, including its hit ordering.
	for (i, &(control, hunter)) in pairs.iter().enumerate() {
		for entity in [control, hunter] {
			let mut probe = app.world_mut().get_mut::<ShapeCaster>(entity).unwrap();
			if i % 2 == 0 {
				probe.enabled = false;
			} else {
				probe.max_hits = 2;
			}
		}
	}
	app.update();
	for (i, &(control, hunter)) in pairs.iter().enumerate() {
		assert_eq!(app.world().get::<ShapeHits>(control), app.world().get::<ShapeHits>(hunter));
		assert_eq!(app.world().get::<ShapeCaster>(hunter).unwrap().enabled, i % 2 != 0);
	}
	for &(control, hunter) in &pairs {
		for entity in [control, hunter] {
			app.world_mut().entity_mut(entity).insert(cast().with_max_distance(0.01));
		}
	}
	app.update();
	check(&app, false);
}

#[test]
fn mixed_rosters_span_pages_and_replace_only_changed_geometry() {
	let mut app = fixture();
	let bodies = CharacterSpecies::VALUES
		.into_iter()
		.enumerate()
		.map(|(i, s)| member_of(&mut app, i as u16, i as f32, s))
		.collect::<Vec<_>>();
	app.update();
	let stats = app.world().resource::<PatchStats>();
	assert_eq!(stats.members, bodies.len());
	assert_eq!((stats.packs, stats.draws, stats.armed), (3, 3, 0));
	assert_eq!(stats.uploaded_bytes, 3 * 960);
	assert!(stats.species.iter().all(|&n| n == 1));
	for &id in &bodies {
		assert!(app.world().get::<Collider>(id).is_some());
		let hull = *app.world().get::<LocomotionCapsule>(id).unwrap();
		assert_eq!(app.world().get::<characters::HitCapsule>(id).copied(), hull.hit_capsule());
		assert_eq!(app.world().get::<characters::HeadCapsule>(id).copied(), hull.head_capsule());
	}
	let first_draw = page(&app).draws[0];
	let second_draw = app.world().resource::<Pages>().active[&(MobId(17), 1)].draws[0];
	app.world_mut().despawn(bodies[1]);
	app.update();
	assert_eq!(page(&app).draws, [first_draw]);
	assert_eq!(page(&app).records[1], [Vec4::ZERO; WORDS]);
	let changed = CharacterSpecies::VALUES[2];
	member_of(&mut app, 1, 4., changed);
	app.update();
	assert_ne!(page(&app).draws, [first_draw]);
	assert_eq!(page(&app).layout[1].unwrap().0, changed);
	assert_eq!(app.world().resource::<Pages>().active[&(MobId(17), 1)].draws, [second_draw]);
	app.insert_resource(BrenalMode::Individual);
	app.update();
	assert_eq!(app.world().resource::<PatchStats>().draws, bodies.len());
}
