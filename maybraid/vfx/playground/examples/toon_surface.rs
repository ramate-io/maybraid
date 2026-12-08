//! Shared static mesh appearance; no production artwork or animation preset.
//! Pass an output directory to save `toon_surface.png` and exit after GPU readback.
use std::{path::PathBuf, time::Instant};

use bevy::{
	app::AppExit,
	core_pipeline::prepass::{DepthPrepass, NormalPrepass},
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured},
};
use maybraid_vfx::{EffectDefinition, EffectLayer, MeshPart, VfxInstance, VfxPlugin, VfxSpawn};

fn main() -> AppExit {
	let mut app = App::new();
	if let Some(directory) = std::env::args_os().nth(1) {
		let directory = PathBuf::from(directory);
		if let Err(error) = std::fs::create_dir_all(&directory) {
			eprintln!("cannot create screenshot directory: {error}");
			return AppExit::error();
		}
		app.insert_resource(Capture {
			path: directory.join("toon_surface.png"),
			started: Instant::now(),
			ready_frames: 0,
			requested: false,
		})
		.insert_resource(bevy::winit::WinitSettings::continuous())
		.add_systems(Update, capture);
	}
	app.add_plugins(DefaultPlugins.set(AssetPlugin {
		file_path: format!("{}/../../assets", env!("CARGO_MANIFEST_DIR")),
		..default()
	}))
	.add_plugins(VfxPlugin)
	.insert_resource(ClearColor(Color::srgb(0.08, 0.09, 0.11)))
	.add_systems(Startup, setup)
	.run()
}

#[derive(Resource)]
struct Capture {
	path: PathBuf,
	started: Instant,
	ready_frames: u32,
	requested: bool,
}

fn capture(
	mut commands: Commands,
	mut capture: ResMut<Capture>,
	instances: Query<&VfxInstance>,
	mut exit: MessageWriter<AppExit>,
) {
	if capture.started.elapsed().as_secs() > 120 {
		error!("surface fixture timed out waiting for readiness or screenshot readback");
		exit.write(AppExit::error());
		return;
	}
	if capture.requested || instances.iter().count() != 3 || instances.iter().any(|i| !i.armed) {
		return;
	}
	// Let material pipelines and both the color and prepass draws settle before capture.
	capture.ready_frames += 1;
	if capture.ready_frames < 60 {
		return;
	}
	capture.requested = true;
	let path = capture.path.clone();
	// Do not mistake an earlier run's image for a successful save in this run.
	if let Err(error) = std::fs::remove_file(&path) {
		if error.kind() != std::io::ErrorKind::NotFound {
			error!("cannot replace fixture screenshot: {error}");
			exit.write(AppExit::error());
			return;
		}
	}
	let mut save = save_to_disk(path.clone());
	commands.spawn(Screenshot::primary_window()).observe(
		move |event: On<ScreenshotCaptured>,
		      mut capture: ResMut<Capture>,
		      mut exit: MessageWriter<AppExit>| {
			let visible = event.image.clone().try_into_dynamic().is_ok_and(|image| {
				let mut blue = 0;
				let mut neutral = 0;
				for pixel in image.to_rgba8().pixels() {
					let [r, g, b, _] = pixel.0.map(u16::from);
					blue += usize::from(b > r + 30 && b > g + 15);
					neutral +=
						usize::from(r.min(g).min(b) > 50 && r.max(g).max(b) - r.min(g).min(b) < 15);
				}
				// Require both the blue standard-material backdrop and the neutral toon
				// sphere. Clear color alone cannot validate either rendering pipeline.
				blue > 100 && neutral > 100
			});
			save(event);
			if !visible {
				warn!(
					"surface fixture has not rendered both materials; retrying after more frames"
				);
				capture.requested = false;
				capture.ready_frames = 0;
				return;
			}
			let saved = path.metadata().is_ok_and(|metadata| metadata.len() > 0);
			exit.write(if saved { AppExit::Success } else { AppExit::error() });
		},
	);
}

fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
) {
	commands.spawn((
		Camera3d::default(),
		DepthPrepass,
		NormalPrepass,
		Transform::from_xyz(3.0, 2.5, 7.0).looking_at(Vec3::Y * 0.5, Vec3::Y),
	));
	let mesh = meshes.add(Sphere::new(0.6).mesh().uv(24, 16));
	let backdrop = meshes.add(Cuboid::new(1.4, 1.4, 0.15));
	let blue = materials.add(StandardMaterial {
		base_color: Color::srgb(0.1, 0.35, 0.8),
		unlit: true,
		..default()
	});
	for (index, dissolve) in [0.0, 0.5, 1.0].into_iter().enumerate() {
		let x = (index as f32 - 1.0) * 2.0;
		let definition = EffectDefinition::new(
			"surface fixture",
			[EffectLayer::mesh(MeshPart::new(mesh.clone(), 600.0).with_dissolve(dissolve))
				.with_transform(
					Transform::from_scale(Vec3::new(0.9, 1.2, 0.8))
						.with_rotation(Quat::from_rotation_y(0.4)),
				)],
		);
		let root = maybraid_vfx::spawn_vfx(
			&mut commands,
			&definition,
			VfxSpawn { seed: Some(7), ..default() },
		);
		commands.entity(root).insert(Transform::from_xyz(x, 0.5, 0.0));
		commands.spawn((
			Mesh3d(backdrop.clone()),
			MeshMaterial3d(blue.clone()),
			Transform::from_xyz(x, 0.5, -0.5),
		));
	}
}
