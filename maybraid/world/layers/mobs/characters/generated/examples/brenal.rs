//! Fixed-step renderer comparison. The Discovery console runs the full AI workload.
//! This fixture drives three character capsules with prescribed velocities instead.
use avian3d::prelude::*;
use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Capturing, Screenshot},
	time::TimeUpdateStrategy,
	window::WindowResolution,
};
use mob_characters::{
	brenal::{BrenalMode, BrenalPlugin, PackImpulse, PatchClock, PatchStats},
	CharacterBrains, CharacterBuild, CharacterInventory, CharacterSpecies, MobCharacter,
};
use mob_intelligence::{MobId, MobSlot};
use std::{path::PathBuf, time::Duration};

fn main() {
	let mut app = App::new();
	app.add_plugins(
		DefaultPlugins
			.set(bevy::render::RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
			.set(WindowPlugin {
				primary_window: Some(Window {
					title: "Maybraid · Brenal".into(),
					resolution: WindowResolution::new(960, 540).with_scale_factor_override(1.),
					..default()
				}),
				..default()
			}),
	)
	.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1. / 30.)))
	.insert_resource(ClearColor(Color::srgb(0.76, 0.81, 0.76)))
	.add_plugins((PhysicsPlugins::default(), BrenalPlugin(BrenalMode::Individual)))
	.add_systems(Startup, setup)
	.add_systems(Update, shoot)
	.add_systems(FixedPreUpdate, drive);
	mob_characters::configure_character_scene_systems(&mut app);
	app.run();
}

fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
) {
	commands.spawn((
		Camera3d::default(),
		Msaa::Off,
		Transform::from_xyz(3.8, 2.35, 7.8).looking_at(Vec3::Y * 0.83, Vec3::Y),
	));
	let tilt = Quat::from_rotation_x(-0.115);
	commands.spawn((
		Mesh3d(meshes.add(Cuboid::new(60., 0.2, 34.))),
		MeshMaterial3d(materials.add(StandardMaterial {
			base_color: Color::srgb(0.69, 0.63, 0.51),
			unlit: true,
			..default()
		})),
		RigidBody::Static,
		Collider::cuboid(60., 0.2, 34.),
		CollisionLayers::ALL,
		Transform::from_translation(tilt * (-Vec3::Y * 0.1)).with_rotation(tilt),
	));
	for (slot, z) in [-1.2, 0., 1.2].into_iter().enumerate() {
		let recipe = MobCharacter {
			num: slot as f32 + 1.,
			build: CharacterBuild::Base,
			species: CharacterSpecies::Brenal,
			inventory: CharacterInventory::Empty,
			brains: CharacterBrains::PackHunter,
		}
		.scene_recipe();
		let x = [2.8, 0., -2.8][slot];
		let y = recipe.locomotion_capsule().half_height();
		let root = recipe.spawn(
			&mut commands,
			Transform::from_translation(Vec3::X * x + tilt * Vec3::new(0., y, z)),
		);
		commands.entity(root).insert((MobId(1), MobSlot(slot as u16), player::Grounded));
	}
}

fn drive(
	clock: Res<PatchClock>,
	mut bodies: Query<(&MobSlot, &mut LinearVelocity, &mut player::WalkableGround)>,
) {
	for (slot, mut v, mut plane) in &mut bodies {
		plane.normal = Quat::from_rotation_x(-0.115) * Vec3::Y;
		v.z = 0.;
		v.x = if (60..148).contains(&clock.0) { 1.32 + f32::from(slot.0) * 0.16 } else { 0. };
	}
}

fn shoot(
	mut commands: Commands,
	mut frame: Local<u32>,
	mut time: ResMut<Time<Virtual>>,
	mut camera: Query<&mut Transform, (With<Camera3d>, Without<MobSlot>)>,
	mut mode: ResMut<BrenalMode>,
	clock: Res<PatchClock>,
	mut events: MessageWriter<PackImpulse>,
	stats: Res<PatchStats>,
	bodies: Query<(&MobSlot, &Transform)>,
	capturing: Query<(), With<Capturing>>,
	mut exit: MessageWriter<AppExit>,
) {
	*frame += 1;
	let f = *frame;
	// Two identical poses straddle the first change of renderer.
	if f == 24 {
		time.pause();
	}
	if f == 26 {
		time.unpause();
	}
	let x = bodies.iter().find(|(slot, _)| slot.0 == 1).map_or(0., |(_, t)| t.translation.x);
	camera.single_mut().unwrap().translation.x = 3.8 + x;
	if f == 26 || f == 75 {
		*mode = BrenalMode::Packed;
	}
	if f == 55 {
		*mode = BrenalMode::Individual;
	}
	// Exercise the actual coarse geometry and come back to the same three bodies.
	if f == 90 {
		*mode = BrenalMode::Adaptive;
		camera.single_mut().unwrap().translation.z = 70.;
	}
	if f == 96 {
		assert_eq!((stats.members, stats.draws, stats.coarse), (3, 1, 1));
		camera.single_mut().unwrap().translation.z = 7.8;
	}
	if f == 102 {
		assert_eq!((stats.members, stats.draws, stats.coarse), (3, 3, 0));
		println!("Adaptive return from coarse mesh passed.");
	}
	if f == 46 {
		let (_, root) = bodies.iter().find(|(slot, _)| slot.0 == 1).unwrap();
		events.write(PackImpulse {
			tick: clock.0,
			center: root.translation,
			radius: 1.5,
			strength: 1.,
		});
	}
	if [24, 29, 42, 48, 60, 85].contains(&f) {
		println!("frame {f} {mode:?} {stats:?}");
		assert_eq!(stats.members, 3);
		assert_eq!(stats.draws, if *mode == BrenalMode::Individual { 3 } else { 1 });
	}
	if let Some(dir) = std::env::var_os("BRENAL_DIR") {
		if [25, 26, 42, 48, 60, 85].contains(&f)
			|| (std::env::var_os("BRENAL_FILM").is_some() && (20..90).contains(&f))
		{
			commands
				.spawn(Screenshot::primary_window())
				.observe(save_to_disk(PathBuf::from(dir).join(format!("{f:03}.png"))));
		}
	}
	if f > 105 && capturing.is_empty() {
		exit.write(AppExit::Success);
	}
}
