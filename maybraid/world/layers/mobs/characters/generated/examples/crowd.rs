//! Render the actual packed meshes for visual review, one PNG per species.
//! Run with CROWD_DIR set to an existing output directory. Set CROWD_SOLO=1
//! to audit the same cast without adding mob IDs or slots.
use avian3d::prelude::*;
use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Capturing, Screenshot},
	time::TimeUpdateStrategy,
	window::WindowResolution,
};
use mob_characters::{
	brenal::{BrenalMode, BrenalPlugin, PatchStats},
	CharacterBrains, CharacterBuild, CharacterInventory, CharacterSpecies, MobCharacter,
};
use mob_intelligence::{MobId, MobSlot};
use std::{path::PathBuf, time::Duration};

#[derive(Resource)]
struct Solo(bool);

fn main() {
	let mut app = App::new();
	app.add_plugins(
		DefaultPlugins
			.set(bevy::render::RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
			.set(WindowPlugin {
				primary_window: Some(Window {
					title: "Maybraid · Kin".into(),
					resolution: WindowResolution::new(640, 480).with_scale_factor_override(1.),
					..default()
				}),
				..default()
			}),
	)
	.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(1. / 30.)))
	.insert_resource(Solo(std::env::var("CROWD_SOLO").as_deref() == Ok("1")))
	.insert_resource(ClearColor(Color::srgb(0.89, 0.86, 0.77)))
	.add_plugins((PhysicsPlugins::default(), BrenalPlugin(BrenalMode::Packed)))
	.add_systems(Startup, setup)
	.add_systems(Update, shoot)
	.insert_resource(Gravity(Vec3::ZERO));
	mob_characters::configure_character_scene_systems(&mut app);
	app.run();
}

fn setup(mut commands: Commands, solo: Res<Solo>) {
	commands.spawn((Camera3d::default(), Msaa::Off, Transform::default()));
	for (i, species) in CharacterSpecies::VALUES.into_iter().enumerate() {
		let recipe = MobCharacter {
			num: i as f32 + 1.,
			build: CharacterBuild::Base,
			species,
			inventory: CharacterInventory::Empty,
			brains: CharacterBrains::Roamer,
		}
		.scene_recipe();
		let y = recipe.locomotion_capsule().half_height();
		let root =
			recipe.spawn(&mut commands, Transform::from_xyz(18. * i as f32, y, -26. * i as f32));
		commands.entity(root).insert(player::Grounded);
		if !solo.0 {
			commands.entity(root).insert((MobId(1), MobSlot(i as u16)));
		}
	}
}

fn shoot(
	mut commands: Commands,
	mut frame: Local<usize>,
	mut camera: Query<&mut Transform, (With<Camera3d>, Without<CharacterSpecies>)>,
	bodies: Query<(&CharacterSpecies, &Transform, &characters::LocomotionCapsule)>,
	stats: Res<PatchStats>,
	solo: Res<Solo>,
	capturing: Query<(), With<Capturing>>,
	mut exit: MessageWriter<AppExit>,
) {
	*frame += 1;
	if *frame < 12 {
		return;
	}
	let i = (*frame - 12) / 3;
	let Some(&species) = CharacterSpecies::VALUES.get(i) else {
		if capturing.is_empty() {
			exit.write(AppExit::Success);
		}
		return;
	};
	assert_eq!(stats.members, CharacterSpecies::VALUES.len());
	assert_eq!(stats.draws, if solo.0 { stats.members } else { 3 });
	let (_, body, hull) = bodies.iter().find(|(kind, _, _)| **kind == species).unwrap();
	let h = hull.half_height() + hull.preview_aabb().max.y;
	let mut focus = body.translation + Vec3::Y * (h * 0.5 - hull.half_height());
	let width = match species {
		CharacterSpecies::Croconot => {
			focus.x += 0.64 * h;
			2.8
		}
		CharacterSpecies::Claber | CharacterSpecies::Thumplus => {
			focus.x += 0.27 * h;
			1.92
		}
		CharacterSpecies::Caole => {
			focus.x += 0.22 * h;
			1.8
		}
		CharacterSpecies::Hars | CharacterSpecies::Ylter | CharacterSpecies::Sonyak => 1.12,
		_ if hull.pronograde => 1.4,
		_ => 1.0,
	};
	let eye = Vec3::new(0.87, 0.22, 0.6).normalize() * h * width * 1.72;
	*camera.single_mut().unwrap() =
		Transform::from_translation(focus + eye).looking_at(focus, Vec3::Y);
	if *frame % 3 == 2 {
		let dir = std::env::var_os("CROWD_DIR").expect("set CROWD_DIR");
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(PathBuf::from(dir).join(format!("{species:?}.png"))));
	}
}
