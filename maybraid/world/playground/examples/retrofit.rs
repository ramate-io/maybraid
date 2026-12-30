//! In-world review of a single fitted Old City Market node, including
//! its mixed-use hall. The seed and orientation come from the real plan.
use bevy::{
	math::vec3,
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot},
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
	yaw_about_xz, Development, OldCityMarket, PadPlan, ShepherdsBuilding, SiteGround,
};
use world_player::PlaygroundMode;

use std::path::PathBuf;
const X: f32 = 21780.;
const Z: f32 = 20858.;
#[derive(Resource)]
struct Study(PathBuf);
fn main() -> Result<(), Box<dyn std::error::Error>> {
	let output = PathBuf::from(std::env::args().nth(1).ok_or("expected output directory")?);
	std::fs::create_dir_all(&output)?;
	let (x, z) = (X, Z);
	let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
	App::new()
		.insert_resource(Study(output))
		.insert_resource(chico::hcsg::ForestClearings(vec![Rect::new(
			X - 35.,
			Z - 76.,
			X + 35.,
			Z + 35.,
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
	views: Vec<(&'static str, Transform)>,
}
fn compose(
	mut commands: Commands,
	mut cameras: Query<(&mut Transform, &mut Camera, &mut Projection), With<Camera3d>>,
	ground: DurhamSurface,
	mut clock: ResMut<SkyClock>,
	tiles: Query<Has<Mesh3d>, With<CascadeChunk>>,
	study: Res<Study>,
	mut capture: Local<Capture>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
	mut exit: MessageWriter<AppExit>,
) {
	let Ok((mut t, mut camera, mut proj)) = cameras.single_mut() else {
		return;
	};
	capture.frame += 1;
	clock.phase = 0.39;
	clock.paused = true;
	let ready = tiles.iter().filter(|v| *v).count();
	if capture.frame > 900 {
		exit.write(AppExit::error());
		return;
	}
	if capture.views.is_empty() {
		camera.is_active = false;
		let center = Vec2::new(X, Z);
		*t = Transform::from_xyz(X, -392., Z + 42.).looking_at(vec3(X, -415., Z), Vec3::Y);
		if ready < 115 || !matches!(ground.water_column_at(center), Ok(None)) {
			return;
		}
		let Some(h) = ground.composed_height_at(center) else {
			return;
		};
		let bounds = Aabb3d::from_min_max(Vec3::ZERO, Vec3::new(300., 64., 300.));
		let Some((plan, _)) = OldCityMarket::plan(&mut Floor(0.), bounds, 73) else {
			exit.write(AppExit::error());
			return;
		};
		let Some(market) = OldCityMarket::build(&plan) else {
			exit.write(AppExit::error());
			return;
		};
		let Some(node) = market.nodes.iter().find(|site| site.hall.is_some()) else {
			exit.write(AppExit::error());
			return;
		};
		let Some(hall) = node.hall.as_ref() else {
			return;
		};
		let core = vec3(node.position.x, node.elevation, node.position.y);
		let plaza = vec3(X, h + 1.55, Z);
		let dir = (hall.center_xz - node.position).normalize();
		let orient = Quat::from_rotation_y(dir.x.atan2(-dir.y));
		let site = Transform::from_translation(plaza - orient * core).with_rotation(orient);
		let center = Transform::from_translation(plaza + vec3(-1., 2.1, 1.))
			.looking_at(plaza + vec3(0., 5., -35.), Vec3::Y);
		let lod = LodRef {
			entity: Entity::PLACEHOLDER,
			previous_transform: &center,
			current_transform: &center,
			bounds: &point_bounds(center.translation),
		};
		macro_rules! draw {
			($building:expr,$pose:expr) => {{
				commands.spawn_scene(posed_scene(
					site * $pose,
					flattened_component_scene($building, &lod, LodSceneLevel::High),
				));
			}};
		}
		let terrace = &node.terrace;
		draw!(&terrace.building, yaw_about_xz(terrace.center_xz, terrace.yaw));
		for b in &node.buildings {
			let pose = yaw_about_xz(b.center_xz, b.yaw);
			match &b.building {
				ShepherdsBuilding::House(h) => draw!(h, pose),
				ShepherdsBuilding::Hut(h) => draw!(h, pose),
			}
		}
		let pose = yaw_about_xz(hall.center_xz, hall.yaw);
		for floor in &hall.building.tower.floors {
			draw!(floor, pose);
		}
		for stair in &hall.building.stairwells {
			draw!(stair, pose);
		}
		draw!(&hall.building.roof, pose);
		let width = terrace.footprint.x + 2.;
		let length = terrace.footprint.y + 44.;
		commands.spawn((
			Mesh3d(meshes.add(Cuboid::new(width, 12., length))),
			MeshMaterial3d(materials.add(Color::srgb_u8(184, 154, 118))),
			Transform::from_translation(plaza + vec3(0., -6.01, -21.)),
		));
		capture.views.push(("square", center));
		capture.views.push((
			"hall",
			Transform::from_translation(plaza + vec3(-16., 14., 28.))
				.looking_at(plaza + vec3(0., 4., -10.), Vec3::Y),
		));
		capture.views.push((
			"stalls",
			Transform::from_translation(plaza + vec3(-5., 2.05, 3.))
				.looking_at(plaza + vec3(11., 2.7, -6.), Vec3::Y),
		));
		eprintln!(
			"Plaza {plaza:?} width {width} length {length} with {} shops",
			node.buildings.len()
		);
	}
	let i = capture.drawn / 14;
	let Some(&(name, pose)) = capture.views.get(i as usize) else {
		exit.write(AppExit::Success);
		return;
	};
	*t = pose;
	if let Projection::Perspective(p) = proj.as_mut() {
		p.fov = 0.89;
	}
	camera.is_active = true;
	eprintln!("{name} {} {ready}", capture.drawn);
	if capture.drawn % 14 == 10 {
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(study.0.join(format!("{name}.png"))));
	}
	capture.drawn += 1;
}
