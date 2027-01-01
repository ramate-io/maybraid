//! Render a kit building on an unmodified, streamed Discovery riverbank.
//! The default location is the Discovery river bend on #1742. River
//! networks differ across hydrology revisions. Refuse dry wheel sites.
use bevy::{
	math::vec3,
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured},
	shape::Aabb3d,
};
use building_components::{flattened_component_scene, posed_scene};
use durham::{CascadeChunk, DurhamSurface};
use lod::{
	lod_ref::{point_bounds, LodRef},
	scene::LodSceneLevel,
};
use maybraid_gameplay::GameplayPlugin;
use maybraid_sky::{ShadowQuality, SkyClock};
use maybraid_world::{player_spawn_xz, WorldPlugin};
use std::{path::Path, time::Duration};
use urbanization_developments::{
	development::dye_house::DyeHouse, Development, PadPlan, SiteGround,
};
use world_player::PlaygroundMode;

#[derive(Resource)]
struct Study {
	bank: Transform,
	camera: Transform,
	fov: f32,
	phase: f32,
	output: String,
	seed: u32,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let mut args = std::env::args().skip(1);
	let output = args.next().ok_or("expected a PNG path")?;
	let mut pose = [21786., 20726., 2.7488935, 10., 8., 26., 0., 5.1, 1.8, 0.79, 0.56];
	for field in &mut pose {
		if let Some(arg) = args.next() {
			*field = arg.parse::<f32>()?;
		}
	}
	let [x, z, yaw, ex, ey, ez, tx, ty, tz, fov, phase] = pose;
	let seed = args.next().map(|arg| arg.parse()).transpose()?.unwrap_or(73);
	// Reserve the rotated workshop and the washing pier before the
	// first grass patches are requested from the stream.
	let bank = Transform::from_xyz(x, 0., z).with_rotation(Quat::from_rotation_y(yaw));
	let center = bank.transform_point(vec3(0., 0., 1.2)).xz();
	let half = Vec2::new(yaw.cos(), yaw.sin()).abs();
	let bounds = half * 8.25 + Vec2::new(half.y, half.x) * 6.;
	let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
	App::new()
		.insert_resource(Study {
			bank,
			seed,
			camera: Transform::from_xyz(ex, ey, ez).looking_at(vec3(tx, ty, tz), Vec3::Y),
			fov,
			phase,
			output,
		})
		.insert_resource(chico::hcsg::ForestClearings(vec![Rect::from_center_half_size(
			center, bounds,
		)]))
		.insert_resource(player_spawn_xz(Some(Vec2::new(x, z))))
		.insert_resource(ShadowQuality::Low)
		.add_plugins(
			DefaultPlugins
				.set(bevy::render::RenderPlugin {
					synchronous_pipeline_compilation: true,
					..default()
				})
				.set(WindowPlugin {
					primary_window: Some(Window { resolution: (1152, 720).into(), ..default() }),
					..default()
				})
				.set(AssetPlugin { file_path: assets.to_string_lossy().into(), ..default() }),
		)
		.add_plugins(WorldPlugin::game())
		.add_plugins(GameplayPlugin)
		.insert_resource(PlaygroundMode::Free)
		.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(
			1. / 60.,
		)))
		.add_systems(PostUpdate, compose.before(TransformSystems::Propagate))
		.add_systems(Update, |mut nodes: Query<&mut Node, Added<Node>>| {
			for mut node in &mut nodes {
				node.display = Display::None;
			}
		})
		.run();
	Ok(())
}

// The study uses a measured datum for the floor. It never applies a flatten
// operation or inserts any scenery into the Discovery terrain.
struct Floor(f32);
impl SiteGround for Floor {
	fn height_at(&mut self, _: f32, _: f32) -> Option<f32> {
		Some(self.0)
	}
	fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
		false
	}
}

#[derive(Default)]
struct Capture {
	frame: u32,
	drawn: u32,
	placed: bool,
}

fn compose(
	mut commands: Commands,
	mut cameras: Query<(&mut Transform, &mut Camera, &mut Projection), With<Camera3d>>,
	ground: DurhamSurface,
	mut clock: ResMut<SkyClock>,
	tiles: Query<Has<Mesh3d>, With<CascadeChunk>>,
	study: Res<Study>,
	mut capture: Local<Capture>,
	mut exit: MessageWriter<AppExit>,
) {
	let Ok((mut t, mut camera, mut proj)) = cameras.single_mut() else {
		return;
	};
	capture.frame += 1;
	clock.phase = study.phase;
	clock.paused = true;
	let mut bank = study.bank;
	let center = bank.translation.xz();
	let wheel = bank.transform_point(vec3(5.16, 0., 5.26)).xz();
	let water = ground.water_column_at(wheel).ok().flatten();
	let floor = ground.composed_height_at(center);
	let ready = tiles.iter().filter(|v| *v).count();
	let total = tiles.iter().count();
	if capture.frame % 30 == 1 {
		eprintln!(
			"Frame {}. Terrain {ready}/{total}, water {water:?}, floor {floor:?}",
			capture.frame
		);
	}
	if !capture.placed {
		camera.is_active = false;
		bank.translation.y = floor.unwrap_or(-100.);
		*t = bank * study.camera;
		if capture.frame > 1500 {
			eprintln!(
				"No dry bank with water at the wheel. Check the seed and hydrology revision."
			);
			exit.write(AppExit::error());
			return;
		}
		if ready < 120 || floor.is_none() || !matches!(ground.water_column_at(center), Ok(None)) {
			return;
		}
		let Some(column) = water else {
			return;
		};
		bank.translation.y = column.surface + 1.15;
		let at = bank.translation;
		let cell = Aabb3d::from_min_max(at - Vec3::splat(12.), at + vec3(12., 20., 12.));
		let Some((plan, _)) = DyeHouse::plan(&mut Floor(at.y), cell, study.seed) else {
			return;
		};
		let Some(h) = DyeHouse::build(&plan) else {
			return;
		};
		let lod = LodRef {
			entity: Entity::PLACEHOLDER,
			previous_transform: &t,
			current_transform: &t,
			bounds: &point_bounds(t.translation),
		};
		let scene = flattened_component_scene(&h, &lod, LodSceneLevel::High);
		commands.spawn_scene(posed_scene(bank, scene));
		capture.placed = true;
		eprintln!("Placed at {at:?}");
	}
	let Some(column) = water else {
		return;
	};
	bank.translation.y = column.surface + 1.15;
	*t = bank * study.camera;
	if let Projection::Perspective(p) = proj.as_mut() {
		p.fov = study.fov;
	}
	// Use the same camera warmup as quarters. Waiting for distant tiles
	// can leave the particle renderer without an active view for too long.
	if capture.drawn == 0 && ready < total && capture.frame < 126 {
		return;
	}
	camera.is_active = true;
	if capture.drawn == 7 {
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(Path::new(&study.output).with_extension("warmup.png")));
	}
	capture.drawn += 1;
	eprintln!("Drawing {}, {ready}/{total} tiles", capture.drawn);
	if capture.drawn == 13 {
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(study.output.clone()))
			.observe(|_: On<ScreenshotCaptured>, mut exit: MessageWriter<AppExit>| {
				exit.write(AppExit::Success);
			});
	}
	// Readback can take more than three frames on software renderers.
	if capture.drawn > 120 {
		eprintln!("Timed out waiting for the riverbank screenshot");
		exit.write(AppExit::error());
	}
}
