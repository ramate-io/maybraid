//! Opt-in color and silhouette review on a flat meadow. Each image uses
//! a complete generated patch and the regular camera and shadow pipelines.
use bevy::{
	prelude::*,
	render::{
		view::screenshot::{save_to_disk, Capturing, Screenshot},
		RenderPlugin,
	},
};
use std::path::PathBuf;
use terrain_rock_field::{Patch, Recipe, RockField, RockFieldPlugin, Surface, SIDE};
use vegetation_grass_field::{GrassFieldPlugin, GrassHabitat, GrassPatch};

#[derive(Resource)]
struct Study {
	seed: u32,
	output: PathBuf,
}

fn main() -> anyhow::Result<()> {
	let mut args = std::env::args().skip(1);
	let Some((seed, output)) = args.next().zip(args.next()) else {
		anyhow::bail!("expected a world seed and an output PNG");
	};
	let study = Study { seed: seed.parse()?, output: output.into() };
	App::new()
		.insert_resource(study)
		.insert_resource(ClearColor(Color::srgb(0.59, 0.76, 0.88)))
		.add_plugins(
			DefaultPlugins
				.set(WindowPlugin {
					primary_window: Some(Window { resolution: (960, 540).into(), ..default() }),
					..default()
				})
				.set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() }),
		)
		.add_plugins((GrassFieldPlugin, RockFieldPlugin))
		.add_systems(Startup, setup)
		.add_systems(Update, capture)
		.run();
	Ok(())
}

fn setup(
	mut commands: Commands,
	study: Res<Study>,
	mut field: ResMut<RockField>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
) -> Result {
	let patch = Patch::generate(study.seed, (0, 0), |_| Ok(Surface { bed: 0., water: None }))
		.map_err(|_| "flat ground unavailable")?;
	let outcrop: Vec<_> = patch.blocks.iter().filter(|b| b.id.recipe != Recipe::Stone).collect();
	let Some(first) = outcrop.first() else { return Err("seed has no outcrop".into()) };
	let center = outcrop.iter().map(|b| b.center).sum::<Vec3>() / outcrop.len() as f32;
	let strike = Vec2::from_angle(first.yaw);
	let eye = center + Vec3::new(-strike.y, 0.23, strike.x) * 32.0;
	info!("outcrop {:?} tone {} at {center:?}", first.id.recipe, first.tone);
	field.patches.insert(patch.owner, patch.into());
	commands.spawn((
		Camera3d::default(),
		Msaa::Off,
		Transform::from_translation(eye).looking_at(center + Vec3::Y, Vec3::Y),
	));
	commands.spawn((
		DirectionalLight { illuminance: 12500., shadow_maps_enabled: true, ..default() },
		Transform::from_xyz(0.55, 1.0, 0.35).looking_at(Vec3::ZERO, Vec3::Y),
	));
	commands.spawn((
		Mesh3d(meshes.add(Plane3d::default().mesh().size(1400., 1400.))),
		MeshMaterial3d(materials.add(Color::srgb(0.46, 0.52, 0.30))),
	));
	commands.spawn(GrassPatch::population(
		Vec2::ZERO,
		SIDE,
		study.seed,
		[GrassHabitat::Meadow; 9],
		|_| Some(0.),
	));
	Ok(())
}

fn capture(
	mut commands: Commands,
	study: Res<Study>,
	mut frame: Local<u32>,
	in_flight: Query<(), With<Capturing>>,
	mut exit: MessageWriter<AppExit>,
) {
	*frame += 1;
	if *frame == 10 {
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(study.output.clone()));
	} else if *frame > 12 && in_flight.is_empty() {
		exit.write(AppExit::Success);
	}
}
