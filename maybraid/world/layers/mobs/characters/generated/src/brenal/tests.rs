use super::*;
use crate::{CharacterBrains, CharacterBuild, CharacterInventory, MobCharacter};
use avian3d::prelude::{Collider, LinearVelocity, RigidBody};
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
	&app.world().resource::<Pages>().active[&PageKey::Roster(MobId(17), 0)]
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
		let filtered = p.records[0][3].truncate();
		assert!(filtered.z > 0. && filtered.z < normal.z);
		let feet = root.translation
			- Vec3::Y * (hull.half_height() - hull.radius)
			- filtered * hull.radius;
		assert!(p.records[0][0].truncate().abs_diff_eq(feet, 0.0001));
		assert_eq!(app.world().get::<Transform>(id), Some(&root));
	}
}

#[test]
fn slope_blend_dampens_seams_and_brief_contact_loss_then_settles() {
	let mut support = ground::VisualSupport::default();
	let incline = Vec3::new(0., 0.8, 0.6);
	assert_eq!(support.follow(incline, true, 0.), (incline, 1.));
	let (up, weight) = support.follow(Vec3::NAN, false, 1. / 60.);
	assert_eq!((up, weight), (incline, 1.));
	assert_eq!(support.follow(Vec3::Y, true, 0.), (up, weight));
	for i in 0..60 {
		// Normals either side of the old hard cutoff on steep ground.
		let y: f32 = if i % 2 == 0 { 0.44 } else { 0.46 };
		let measured = Vec3::new(0., y, (1. - y * y).sqrt());
		let (up, _) = support.follow(measured, true, 1. / 60.);
		if i > 30 {
			assert!((up.y - 0.45).abs() < 0.003);
		}
	}
	for _ in 0..60 {
		support.follow(incline, true, 1. / 60.);
	}
	assert_eq!(support.follow(incline, true, 0.), (incline, 1.));
	for _ in 0..60 {
		support.follow(Vec3::ZERO, false, 1. / 60.);
	}
	assert_eq!(support.follow(Vec3::ZERO, false, 0.), (Vec3::Y, 0.));
}

#[test]
fn stationary_crowd_members_ignore_solver_velocity_and_tiny_position_corrections() {
	let mut app = fixture();
	let animal = member(&mut app, 0, 0.);
	app.update();
	app.world_mut().entity_mut(animal).insert(LinearVelocity(Vec3::X));
	for i in 0..10 {
		if let Some(mut root) = app.world_mut().get_mut::<Transform>(animal) {
			root.translation.x = (i % 2) as f32 * 0.0005;
		}
		app.update();
		let record = page(&app).records[0];
		assert_eq!(record[1].w, 0.);
		assert_eq!(record[2].xz(), Vec2::ZERO);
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
	let second_draw =
		app.world().resource::<Pages>().active[&PageKey::Roster(MobId(17), 1)].draws[0];
	app.world_mut().despawn(bodies[1]);
	app.update();
	assert_eq!(page(&app).draws, [first_draw]);
	assert_eq!(page(&app).records[1], [Vec4::ZERO; WORDS]);
	let changed = CharacterSpecies::VALUES[2];
	member_of(&mut app, 1, 4., changed);
	app.update();
	assert_ne!(page(&app).draws, [first_draw]);
	assert_eq!(page(&app).layout[1].unwrap().0, changed);
	assert_eq!(
		app.world().resource::<Pages>().active[&PageKey::Roster(MobId(17), 1)].draws,
		[second_draw]
	);
	app.insert_resource(BrenalMode::Individual);
	app.update();
	assert_eq!(app.world().resource::<PatchStats>().draws, bodies.len());
}

#[test]
fn spotted_enemies_take_one_attributed_hit_per_swing_across_tier_changes() {
	use combat_targeting::{
		sync_spotted_to_combat_targeting, CombatTargeting, CombatTargetingPlugin,
		CombatTargetingSystems, TargetSource,
	};
	use damage::{DamageApplied, DamagePlugin};
	use spotting_intelligence::{SpottedContact, SpottingUser};

	for (species, amount) in [
		(CharacterSpecies::Brenal, 16.),
		(CharacterSpecies::Claber, 21.),
		(CharacterSpecies::Croconot, 26.),
	] {
		let mut app = fixture();
		app.add_plugins((DamagePlugin, CombatTargetingPlugin)).add_systems(
			Update,
			sync_spotted_to_combat_targeting.before(CombatTargetingSystems::Rank),
		);
		crate::attack::configure(&mut app);
		let hunter = member_of(&mut app, 0, 0., species);
		let grazer = member_of(&mut app, 1, 1., CharacterSpecies::Hars);
		let bystander = member_of(&mut app, 2, 0.6, CharacterSpecies::Ylter);
		app.update();
		assert!(app.world().get::<PackAttack>(grazer).is_none());
		let mut sight = SpottingUser::default();
		for target in [grazer, bystander] {
			let position = app.world().get::<Transform>(target).unwrap().translation;
			sight.contacts.insert(
				target,
				SpottedContact::new(target, position, Vec3::ZERO, position, None, 0., 0.1),
			);
		}
		app.world_mut().entity_mut(hunter).insert(sight);
		app.world_mut()
			.get_mut::<CombatTargeting>(hunter)
			.unwrap()
			.include(grazer, TargetSource::ENEMYSHIP);
		let mut cursor = app.world().resource::<Messages<DamageApplied>>().get_cursor();
		let mut received = Vec::new();
		for step in 0..56 {
			if step == 8 {
				app.insert_resource(BrenalMode::Individual);
			}
			let now = app.world().resource::<Time>().elapsed_secs();
			app.world_mut()
				.get_mut::<SpottingUser>(hunter)
				.unwrap()
				.contacts
				.get_mut(&grazer)
				.unwrap()
				.last_success_at = now;
			app.update();
			let phase = page(&app).records[0][2].y;
			if step == 10 {
				assert!(phase > 0. && phase < 1.);
				assert_eq!(app.world().get::<Health>(grazer).unwrap().current, 100.);
			}
			for event in cursor.read(app.world().resource::<Messages<DamageApplied>>()) {
				assert!((1.0..1.1).contains(&phase));
				received.push((event.source, event.target, event.applied));
			}
		}
		assert_eq!(received, [(Some(hunter), grazer, amount)]);
		assert_eq!(app.world().get::<Health>(grazer).unwrap().current, 100. - amount);
		assert_eq!(page(&app).records[0][2].y, 0.);
	}
}

#[test]
fn ducking_out_of_range_during_windup_evades_the_hit() {
	use combat_targeting::{CombatContact, CombatTargeting, TargetSource};
	let mut app = fixture();
	app.add_plugins(damage::DamagePlugin);
	crate::attack::configure(&mut app);
	let hunter = member(&mut app, 0, 0.);
	let grazer = member_of(&mut app, 1, 1., CharacterSpecies::Hars);
	app.update();
	let position = app.world().get::<Transform>(grazer).unwrap().translation;
	let mut targeting = app.world_mut().get_mut::<CombatTargeting>(hunter).unwrap();
	targeting.include(grazer, TargetSource::ENEMYSHIP);
	targeting.upsert_contact(CombatContact {
		subject: grazer,
		position,
		movement_vector: Vec3::ZERO,
		visible_point: position,
		visible_head: None,
		last_spotted_at: 0.,
	});
	targeting.rebalance(0.);
	app.update();
	app.update();
	assert!(page(&app).records[0][2].y > 0.);
	app.world_mut().get_mut::<Transform>(grazer).unwrap().translation.x = 8.;
	for _ in 0..18 {
		app.update();
	}
	assert!(page(&app).records[0][2].y > 1.);
	assert_eq!(app.world().get::<Health>(grazer).unwrap().current, 100.);
}

#[test]
fn downed_pack_member_falls_then_yields_to_the_spirit_effect() {
	let mut app = fixture();
	let body = member(&mut app, 0, 0.);
	member(&mut app, 1, 1.);
	app.update();
	app.world_mut().get_mut::<Health>(body).unwrap().current = 0.;
	app.update();
	assert_eq!(page(&app).mask, 3);
	assert!(page(&app).records[0][0].w > 0.);
	let at = app.world().resource::<Time>().elapsed_secs();
	app.world_mut()
		.entity_mut(body)
		.insert(Downed { at, source: None, point: Vec3::ZERO });
	app.update();
	assert_eq!(page(&app).mask, 3);
	assert!(page(&app).records[0][2].y < 0.);
	for _ in 0..40 {
		app.update();
	}
	assert_eq!(page(&app).records[0][2].y, -1.);
	let visual = app
		.world()
		.get::<Children>(body)
		.unwrap()
		.iter()
		.find(|&id| app.world().get::<CrowdMember>(id).is_some())
		.unwrap();
	app.world_mut().entity_mut(visual).insert(Visibility::Hidden);
	app.update();
	assert_eq!(page(&app).mask, 2);
}

#[test]
fn independent_actors_share_the_kin_cast_without_claiming_roster_slots() {
	let mut app = fixture();
	member(&mut app, 0, 0.);
	let mut actors = Vec::new();
	for (i, species) in CharacterSpecies::VALUES.into_iter().enumerate() {
		let actor = member_of(&mut app, 0, i as f32 + 1., species);
		// Exercise both an absent key and partially populated scene metadata.
		app.world_mut().entity_mut(actor).remove::<MobSlot>();
		if i % 2 == 0 {
			app.world_mut().entity_mut(actor).remove::<MobId>();
		}
		actors.push((actor, species));
	}
	for mode in [BrenalMode::Packed, BrenalMode::Individual, BrenalMode::Adaptive] {
		app.insert_resource(mode);
		app.update();
		let pages = &app.world().resource::<Pages>().active;
		assert_eq!(pages.len(), actors.len() + 1);
		for &(actor, species) in &actors {
			let page = &pages[&PageKey::Independent(actor)];
			assert_eq!(page.mask, 1);
			assert_eq!(page.layout[0].unwrap().0, species);
			assert_eq!(page.draws.len(), 1);
			assert!(app.world().get::<Mesh3d>(page.draws[0]).is_some());
		}
	}
	for (actor, _) in actors {
		app.world_mut().despawn(actor);
	}
	app.update();
	assert_eq!(app.world().resource::<Pages>().active.len(), 1);
	assert_eq!(page(&app).mask, 1);
}

#[test]
fn shared_patch_combines_distinct_rosters_and_reuses_a_vacant_lane() {
	let mut app = fixture();
	app.insert_resource(BrenalMode::Adaptive);
	let camera = app.world_mut().spawn((Camera3d::default(), GlobalTransform::IDENTITY)).id();
	let district = app.world_mut().spawn_empty().id();
	let mut hosts = Vec::new();
	for start in [0, 1, 3] {
		hosts.push(app.world_mut().spawn(CrowdPatch::new(district, start)).id());
	}
	let spawn = |app: &mut App, i: usize, host: usize, slot: u16| {
		let entity = member_of(app, slot, i as f32, CharacterSpecies::PLAYER_SCALE_BIPEDS[i]);
		app.world_mut()
			.entity_mut(entity)
			.insert((MobId(17 + host as u64), MemberOf { mob: hosts[host], slot }));
		entity
	};
	let mut bodies = [
		spawn(&mut app, 0, 0, 0),
		spawn(&mut app, 1, 1, 0),
		spawn(&mut app, 2, 1, 1),
		spawn(&mut app, 3, 2, 0),
	];
	app.update();
	let key = PageKey::Shared(district);
	let original = app.world().resource::<Pages>().active[&key].buffer.id();
	for (distance, tier) in [(5., Tier::Near), (80., Tier::Far), (5., Tier::Near)] {
		app.world_mut()
			.entity_mut(camera)
			.insert(GlobalTransform::from_xyz(0., 0., distance));
		app.update();
		let pages = app.world().resource::<Pages>();
		assert_eq!(pages.active.len(), 1);
		let page = &pages.active[&key];
		assert_eq!(page.buffer.id(), original);
		assert_eq!(page.tier, Some(tier));
		assert_eq!((page.mask, page.draws.len()), (15, 1));
		for (lane, body) in bodies.iter().enumerate() {
			assert_eq!(page.records[lane][0].x, lane as f32);
			assert!(app.world().get::<Collider>(*body).is_some());
		}
	}
	app.world_mut().despawn(bodies[1]);
	app.update();
	let page = &app.world().resource::<Pages>().active[&key];
	assert_eq!(page.mask, 13);
	assert_eq!(page.records[1], [Vec4::ZERO; WORDS]);
	let draw = page.draws[0];
	bodies[1] = spawn(&mut app, 1, 1, 0);
	app.update();
	let page = &app.world().resource::<Pages>().active[&key];
	assert_eq!(page.draws, [draw]);
	assert_eq!(page.mask, 15);
	for body in bodies {
		app.world_mut().despawn(body);
	}
	app.update();
	assert!(app.world().resource::<Pages>().patch(district).is_none());
	assert!(app.world().get_entity(draw).is_err());
}
