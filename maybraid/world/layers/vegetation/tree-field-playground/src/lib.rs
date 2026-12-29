//! BotW-like GPU tree-canopy playground: orbit, grove edge, slopes, LOD, wind.

mod art;
mod camera;
mod capture;
mod commands;
mod ecology;
mod ground;
mod kit;
mod pilot;
mod scene;
mod ui;
mod world;

pub use commands::{PLAYGROUND_CLI_NAME, PlaygroundCommand};
pub use game_commands::command::PendingStartupCommand;

use bevy::prelude::*;
use bevy::window::{PresentMode, Window, WindowResolution};
use camera_controls::look::CameraLookPlugin;
use capture::CaptureSession;
use game_commands::command::GameCommandPlugin;
use terrain_shaders::TerrainShaderPlugin;
use vegetation_bush_field::BushFieldPlugin;
use vegetation_components::CanopyShadowMode;
use vegetation_grass_field::GrassFieldPlugin;
use vegetation_tree_field::TreeFieldPlugin;

pub fn run() {
	let capturing = CaptureSession::from_env();
	let resolution = if capturing.is_some() {
		let (w, h) = CaptureSession::window_resolution();
		WindowResolution::new(w, h).with_scale_factor_override(1.0)
	} else {
		WindowResolution::new(1280, 720)
	};
	let mut app = App::new();
	let assets = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../assets");
	app.add_plugins(
		DefaultPlugins
			.set(AssetPlugin { file_path: assets.to_string_lossy().into_owned(), ..default() })
			.set(WindowPlugin {
				primary_window: Some(Window {
					title: "vegetation-tree-field-playground".into(),
					resolution,
					present_mode: PresentMode::AutoNoVsync,
					..default()
				}),
				..default()
			}),
	)
	.insert_resource(ClearColor(Color::srgb(0.62, 0.78, 0.92)))
	.insert_resource(if capturing.is_some() {
		CanopyShadowMode::Off
	} else {
		CanopyShadowMode::Full
	})
	.add_plugins(TerrainShaderPlugin)
	.add_plugins(vegetation_shaders::VegetationShadersPlugin)
	.add_plugins(vegetation_shaders::VegetationMaterialRefPlugin)
	.add_plugins(material_ref::MaterialRefPlugin::<
		vegetation_shaders::StandaloneVegetationMaterialLib<'_>,
	>::default())
	.add_plugins(scene_ref::SceneRefPlugin)
	.add_plugins(vegetation_components::VegetationProceduralPlugin)
	.add_plugins(GrassFieldPlugin)
	.add_plugins(BushFieldPlugin)
	.add_plugins(TreeFieldPlugin)
	.add_plugins(CameraLookPlugin::default())
	.add_plugins(
		GameCommandPlugin::<PlaygroundCommand>::with_config(ui::ui_config()).with_drawer_config(
			game_commands::ui::GameCommandDrawerConfig {
				open_at_start: capturing.is_none(),
				..default()
			},
		),
	)
	.add_systems(
		Startup,
		(
			setup_lighting,
			camera::setup_camera,
			ground::setup_ground,
			scene::spawn_default_scene.run_if(not(resource_exists::<CaptureSession>)),
		),
	)
	.add_systems(
		Update,
		(
			camera::camera_controller.run_if(not(resource_exists::<CaptureSession>)),
			ui::sync_command_status_text.before(game_commands::ui::update_debug_ui),
		),
	);
	if let Some(session) = capturing {
		if session.has_visual_review_shots() {
			capture::install_pipeline_readiness(&mut app);
		}
		app.insert_resource(session).add_systems(Update, capture::tick_capture);
	}
	app.run();
}

fn setup_lighting(mut commands: Commands, capturing: Option<Res<CaptureSession>>) {
	use std::f32::consts::PI;
	let shadow_maps = capturing.is_none();
	commands.insert_resource(GlobalAmbientLight {
		color: Color::srgb(0.72, 0.82, 0.95),
		brightness: 280.0,
		affects_lightmapped_meshes: true,
	});
	commands.spawn((
		DirectionalLight {
			illuminance: 12_000.0,
			color: Color::srgb(1.0, 0.94, 0.82),
			shadow_maps_enabled: shadow_maps,
			..default()
		},
		Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, -PI / 3.2, PI / 5.0, 0.0)),
		capture::KeySun,
	));
	commands.spawn((
		DirectionalLight {
			illuminance: 3_200.0,
			color: Color::srgb(0.55, 0.70, 1.0),
			shadow_maps_enabled: false,
			..default()
		},
		Transform::from_rotation(Quat::from_euler(EulerRot::XYZ, PI / 5.0, -PI / 4.0, 0.0)),
		capture::FillSky,
	));
}
