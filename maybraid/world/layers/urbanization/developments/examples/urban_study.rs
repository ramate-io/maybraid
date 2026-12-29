//! Fixed camera, offscreen renderer for the Richmond playground studies.
use anyhow::Result;
use bevy::{
	camera::RenderTarget,
	prelude::*,
	render::{
		render_resource::{PollType, TextureFormat},
		renderer::RenderDevice,
		view::screenshot::{save_to_disk, Screenshot},
		RenderPlugin,
	},
	shape::Aabb3d,
	window::ExitCondition,
	winit::WinitPlugin,
};
use building_components::{flattened_component_scene, posed_scene, BuildingComponents};
use building_shaders::paving::{PavingMaterial, PavingPatch, PavingPlugin};
use building_shaders::{
	BuildingShadersPlugin, UrbanMaterialLib, UrbanMaterialRefPlugin, UrbanSurfaceMaterial,
};
use lod::{
	lod_ref::{point_bounds, LodRef},
	scene::LodSceneLevel,
};
use material_ref::MaterialRefPlugin;
use scene_ref::SceneRefPlugin;
use std::{path::Path, time::Instant};
use urbanization_developments::{
	yaw_about_xz, Development, OldCityMarket, PadPlan, ShepherdsBuilding, SiteGround,
};

struct Dry;
impl SiteGround for Dry {
	fn height_at(&mut self, _: f32, _: f32) -> Option<f32> {
		Some(0.)
	}
	fn hydro_overlaps(&mut self, _: &PadPlan) -> bool {
		false
	}
}

fn draw(world: &mut World, building: &impl BuildingComponents, pose: Transform, eye: Transform) {
	let lod = LodRef {
		entity: Entity::PLACEHOLDER,
		previous_transform: &eye,
		current_transform: &eye,
		bounds: &point_bounds(eye.translation),
	};
	let scene = flattened_component_scene(building, &lod, LodSceneLevel::High);
	world.commands().spawn_scene(posed_scene(pose, scene));
}

fn market(world: &mut World) -> Result<Vec<(&'static str, Transform)>> {
	let bounds = Aabb3d::from_min_max(Vec3::ZERO, Vec3::new(300., 64., 300.));
	let (plan, _) =
		OldCityMarket::plan(&mut Dry, bounds, 73).ok_or_else(|| anyhow::anyhow!("market plan"))?;
	let market = OldCityMarket::build(&plan).ok_or_else(|| anyhow::anyhow!("market build"))?;
	let core = market
		.nodes
		.iter()
		.max_by_key(|s| s.buildings.len())
		.ok_or_else(|| anyhow::anyhow!("market core"))?;
	let at = Vec3::new(core.position.x, core.elevation, core.position.y);
	let lane = Transform::from_translation(at + Vec3::new(0., 2., 0.))
		.looking_at(at + Vec3::new(10., 2., -10.), Vec3::Y);
	eprintln!("core={at:?} sites={} stalls={}", market.nodes.len(), market.stall_count());
	for t in market.terraces() {
		draw(world, &t.building, yaw_about_xz(t.center_xz, t.yaw), lane);
	}
	for b in market.buildings() {
		let pose = yaw_about_xz(b.center_xz, b.yaw);
		match &b.building {
			ShepherdsBuilding::House(h) => draw(world, h, pose, lane),
			ShepherdsBuilding::Hut(h) => draw(world, h, pose, lane),
		}
	}
	Ok(vec![
		(
			"overlook",
			Transform::from_translation(at + Vec3::new(52., 51., 58.)).looking_at(at, Vec3::Y),
		),
		(
			"roofs",
			Transform::from_translation(at + Vec3::new(17., 10., 19.)).looking_at(at, Vec3::Y),
		),
		("lane", lane),
	])
}

fn repeat(world: &mut World, facade: bool, packed: bool) -> Result<Transform> {
	// The parity fixture deliberately freezes the dimensions and tessellation.
	let pose = if facade {
		Transform::from_xyz(0., 3.5, 0.)
			.with_rotation(Quat::from_rotation_x(std::f32::consts::FRAC_PI_2))
	} else {
		Transform::from_xyz(0., 1., 0.).with_rotation(Quat::from_rotation_z(0.05))
	};
	let stone = urbanization_developments::paving::dressed_stone();
	if packed {
		let material = world.resource_mut::<Assets<PavingMaterial>>().add(PavingMaterial {
			params: building_shaders::UrbanSurfaceUniform::from_material_ref(&stone),
		});
		let mesh = world.resource_mut::<Assets<Mesh>>().add(PavingPatch::mesh()?);
		for patch in patches(pose) {
			world.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), patch.0));
		}
	} else {
		let material = world
			.resource_mut::<Assets<UrbanSurfaceMaterial>>()
			.add(UrbanSurfaceMaterial::from_material_ref(&stone));
		let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::default());
		let mut place = |transform| {
			world.spawn((Mesh3d(mesh.clone()), MeshMaterial3d(material.clone()), transform));
		};
		if facade {
			for i in 0..40 {
				for j in 0..7 {
					let local = Transform::from_xyz(i as f32 - 19.5, 0., j as f32 - 3.)
						.with_scale(Vec3::new(0.97, 0.11, 0.97));
					place(pose * local);
				}
			}
		} else {
			for patch in patches(pose) {
				for x in 0..PavingPatch::SIDE {
					for z in 0..PavingPatch::SIDE {
						if let Some(t) = patch.stone(x, z) {
							place(t);
						}
					}
				}
			}
		}
	}
	Ok((pose * Transform::from_xyz(12., 8., 10.))
		.looking_at(pose.translation, pose.rotation * Vec3::Y))
}

fn patches(pose: Transform) -> impl Iterator<Item = PavingPatch> {
	(0..8).map(move |i| {
		PavingPatch(
			pose * Transform::from_xyz(i as f32 * 5. - 17.5, 0., 0.)
				.with_scale(Vec3::new(5., 0.11, 7.)),
		)
	})
}

fn main() -> Result<()> {
	let mut args = std::env::args().skip(1);
	let name = args
		.next()
		.ok_or_else(|| anyhow::anyhow!("expected market, lane, patch or facade"))?;
	let dir = args.next().ok_or_else(|| anyhow::anyhow!("expected output directory"))?;
	std::fs::create_dir_all(&dir)?;
	let frames: usize = args.next().unwrap_or_else(|| "5".into()).parse()?;
	anyhow::ensure!(frames > 0, "supply a positive sample count");
	let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../../assets");
	let mut app = App::new();
	app.add_plugins(
		DefaultPlugins
			.set(WindowPlugin {
				primary_window: None,
				exit_condition: ExitCondition::DontExit,
				..default()
			})
			.set(RenderPlugin { synchronous_pipeline_compilation: true, ..default() })
			.set(AssetPlugin { file_path: assets.to_string_lossy().into(), ..default() })
			.disable::<WinitPlugin>(),
	)
	.add_plugins((
		SceneRefPlugin,
		BuildingShadersPlugin,
		PavingPlugin,
		UrbanMaterialRefPlugin,
		MaterialRefPlugin::<UrbanMaterialLib<'_>>::default(),
	))
	.insert_resource(ClearColor(Color::srgb(0.71, 0.82, 0.86)));
	app.finish();
	app.cleanup();
	let world = app.world_mut();
	let image = world.resource_mut::<Assets<Image>>().add(Image::new_target_texture(
		800,
		450,
		TextureFormat::Rgba8UnormSrgb,
		None,
	));
	let camera = world
		.spawn((Camera3d::default(), RenderTarget::Image(image.clone().into()), Msaa::Off))
		.id();
	world.spawn((
		DirectionalLight { illuminance: 12000., shadow_maps_enabled: true, ..default() },
		Transform::from_xyz(6., 8., 4.).looking_at(Vec3::ZERO, Vec3::Y),
	));
	let floor = world
		.resource_mut::<Assets<Mesh>>()
		.add(Plane3d::default().mesh().size(1000., 1000.));
	let clay = world
		.resource_mut::<Assets<StandardMaterial>>()
		.add(Color::srgb(0.59, 0.54, 0.38));
	world.spawn((Mesh3d(floor), MeshMaterial3d(clay), Transform::from_xyz(0., -0.08, 0.)));
	eprintln!("mesh_input_bytes={}", std::mem::size_of::<bevy::pbr::MeshInputUniform>());
	let initial = world.entities().count_spawned();
	let start = Instant::now();
	let views = match name.as_str() {
		"market" => market(world)?,
		"lane" | "facade" | "patch" => {
			vec![("parity", repeat(world, name == "facade", name == "patch")?)]
		}
		_ => anyhow::bail!("unknown scene"),
	};
	world.flush();
	eprintln!(
		"admission={:?} added={}",
		start.elapsed(),
		world.entities().count_spawned() - initial
	);
	for (shot, pose) in views {
		app.world_mut().entity_mut(camera).insert(pose);
		let mut times = Vec::new();
		let mut updates = Vec::new();
		let warmup = if name == "market" { 18 } else { 6 };
		for frame in 0..warmup + frames + 4 {
			if frame == warmup + frames {
				app.world_mut()
					.spawn(Screenshot::image(image.clone()))
					.observe(save_to_disk(format!("{dir}/{name}-{shot}.png")));
			}
			let now = Instant::now();
			app.update();
			let update = now.elapsed();
			app.world()
				.resource::<RenderDevice>()
				.wgpu_device()
				.poll(PollType::Wait { submission_index: None, timeout: None })?;
			if (warmup..warmup + frames).contains(&frame) {
				times.push(now.elapsed());
				updates.push(update);
			}
		}
		updates.sort();
		eprintln!(
			"app.update p50/p95/p99={:?}",
			[50, 95, 99].map(|p| updates[updates.len() * p / 100])
		);
		times.sort();
		let world = app.world_mut();
		let meshes = world.query::<&Mesh3d>().iter(world).count();
		eprintln!(
			"{shot} entities={} mesh_instances={meshes} samples={} p50/p95/p99={:?}",
			world.entities().count_spawned(),
			times.len(),
			[50, 95, 99].map(|p| times[times.len() * p / 100])
		);
	}
	Ok(())
}
