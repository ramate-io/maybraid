//! Repeatable strike footage. Stage three sightings and stationary targets.
//! Production targeting, timers, shader, flinch and damage resolve each encounter.
//! Set STRIKE_DIR to an existing directory to write 30 fps PNG sequences.
//! Set STRIKE_DOWN=1 to stage lethal contact and show the packed fall.
use avian3d::prelude::LinearVelocity;
use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Capturing, Screenshot},
	time::TimeUpdateStrategy,
	window::WindowResolution,
};
use combat_targeting::{
	sync_spotted_to_combat_targeting, CombatTargeting, CombatTargetingPlugin,
	CombatTargetingSystems, TargetSource,
};
use damage::{DamageApplied, DamagePlugin, Health};
use mob_characters::{
	brenal::{BrenalMode, BrenalPlugin},
	CharacterBrains, CharacterBuild, CharacterInventory, CharacterSpecies, MobCharacter,
};
use mob_intelligence::{MobId, MobSlot};
use spotting_intelligence::{SpottedContact, SpottingUser};
use std::{path::PathBuf, time::Duration};

const SPECIES: [CharacterSpecies; 3] =
	[CharacterSpecies::Brenal, CharacterSpecies::Claber, CharacterSpecies::Croconot];
const FRAMES: usize = 56;

#[derive(Resource, Default)]
struct Reel {
	pairs: Vec<(Entity, Entity, Transform)>,
	hits: [usize; 3],
	frame: usize,
	lethal: bool,
}

fn main() {
	let mut app = App::new();
	app.add_plugins(
		DefaultPlugins
			.set(bevy::render::RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
			.set(WindowPlugin {
				primary_window: Some(Window {
					resolution: WindowResolution::new(960, 540).with_scale_factor_override(1.),
					..default()
				}),
				..default()
			}),
	)
	.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1. / 30.)))
	.insert_resource(ClearColor(Color::srgb(0.78, 0.84, 0.79)))
	.init_resource::<Reel>()
	.add_plugins((DamagePlugin, CombatTargetingPlugin, BrenalPlugin(BrenalMode::Packed)))
	.add_systems(Startup, setup)
	.add_systems(
		Update,
		(cue, sync_spotted_to_combat_targeting)
			.chain()
			.before(CombatTargetingSystems::Rank),
	)
	.add_systems(Last, record);
	mob_characters::configure_character_scene_systems(&mut app);
	app.run();
}

fn setup(
	mut commands: Commands,
	mut reel: ResMut<Reel>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
) {
	reel.lethal = std::env::var_os("STRIKE_DOWN").is_some_and(|v| v == "1");
	commands.spawn((Camera3d::default(), Transform::default()));
	let floor = meshes.add(Cylinder::new(1., 0.02).mesh().resolution(96).build());
	let sand = materials.add(StandardMaterial {
		base_color: Color::srgb(0.84, 0.74, 0.58),
		unlit: true,
		..default()
	});
	let shade = materials.add(StandardMaterial {
		base_color: Color::srgb(0.62, 0.54, 0.43),
		unlit: true,
		..default()
	});
	for (i, kind) in SPECIES.into_iter().enumerate() {
		let recipe = |species, brains| {
			MobCharacter {
				num: i as f32 + 0.37,
				build: CharacterBuild::Base,
				species,
				inventory: CharacterInventory::Empty,
				brains,
			}
			.scene_recipe()
		};
		let hunter = recipe(kind, CharacterBrains::PackHunter);
		let grazer = recipe(CharacterSpecies::Hars, CharacterBrains::Grazinger);
		let hull = hunter.locomotion_capsule();
		let h = hull.half_height() + hull.preview_aabb().max.y;
		let other = grazer.locomotion_capsule();
		let length = h * [1.19, 1.79, 2.34][i] + other.radius * 0.55;
		let x = i as f32 * 60.;
		let a = hunter.spawn(&mut commands, Transform::from_xyz(x, hull.half_height(), 0.));
		let b =
			grazer.spawn(&mut commands, Transform::from_xyz(x + length, other.half_height(), 0.));
		for (lane, id, at, size) in
			[(0, a, x, h * [0.75, 1.18, 1.72][i]), (1, b, x + length, other.half_height() * 1.17)]
		{
			commands.entity(id).insert((
				MobId(1 + 2 * i as u64 + lane),
				MobSlot(0),
				player::Grounded,
				LinearVelocity::ZERO,
			));
			commands.spawn((
				Mesh3d(floor.clone()),
				MeshMaterial3d(shade.clone()),
				Transform::from_xyz(at, 0., 0.).with_scale(Vec3::new(size, 0.25, size * 0.38)),
			));
		}
		commands.entity(a).insert(SpottingUser::default());
		let width = length + h * [1.2, 1.55, 1.98][i] + other.half_height() * 1.6;
		let focus = Vec3::new(x + length + other.half_height() * 1.6 - width * 0.5, h * 0.51, 0.);
		commands.spawn((
			Mesh3d(floor.clone()),
			MeshMaterial3d(sand.clone()),
			Transform::from_xyz(focus.x, -0.013, 0.).with_scale(Vec3::new(
				width * 0.7,
				1.,
				width * 0.45,
			)),
		));
		let eye = Vec3::new(-0.14, [0.12, 0.21, 0.26][i], 1.).normalize() * width * 0.88;
		reel.pairs.push((
			a,
			b,
			Transform::from_translation(focus + eye).looking_at(focus, Vec3::Y),
		));
		println!("{kind:?} height={h} range={length} width={width}");
	}
}

fn cue(
	mut reel: ResMut<Reel>,
	time: Res<Time>,
	mut camera: Query<&mut Transform, With<Camera3d>>,
	mut hunters: Query<(&mut CombatTargeting, &mut SpottingUser)>,
	bodies: Query<&Transform, Without<Camera3d>>,
	mut hp: Query<&mut Health>,
) {
	reel.frame += 1;
	let Some(frame) = reel.frame.checked_sub(12) else { return };
	let Some(&(a, b, pose)) = reel.pairs.get(frame / FRAMES) else { return };
	*camera.single_mut().unwrap() = pose;
	if frame % FRAMES == 0 && reel.lethal {
		hp.get_mut(b).unwrap().current = 15.;
	}
	if frame % FRAMES < 7 || frame % FRAMES >= 29 {
		return;
	}
	let position = bodies.get(b).unwrap().translation;
	let (mut targets, mut sight) = hunters.get_mut(a).unwrap();
	targets.include(b, TargetSource::ENEMYSHIP);
	sight.contacts.insert(
		b,
		SpottedContact::new(b, position, Vec3::ZERO, position, None, time.elapsed_secs(), 0.1),
	);
}

fn record(
	mut reel: ResMut<Reel>,
	mut commands: Commands,
	mut hits: MessageReader<DamageApplied>,
	hp: Query<&Health>,
	captures: Query<(), With<Capturing>>,
	mut exit: MessageWriter<AppExit>,
) {
	let Some(frame) = reel.frame.checked_sub(12) else { return };
	for hit in hits.read() {
		let i = reel
			.pairs
			.iter()
			.position(|&(a, b, _)| hit.source == Some(a) && hit.target == b)
			.unwrap();
		assert!(hit.applied > 0.);
		if reel.lethal {
			assert_eq!(hp.get(hit.target).unwrap().current, 0.);
		}
		reel.hits[i] += 1;
		println!(
			"impact {:?} frame={} damage={} hp={}",
			SPECIES[i],
			frame,
			hit.applied,
			hp.get(hit.target).unwrap().current
		);
	}
	if frame >= FRAMES * 3 {
		if captures.is_empty() {
			assert_eq!(reel.hits, [1, 1, 1]);
			exit.write(AppExit::Success);
		}
	} else if let Some(dir) = std::env::var_os("STRIKE_DIR") {
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(PathBuf::from(dir).join(format!("{frame:03}.png"))));
	}
}
