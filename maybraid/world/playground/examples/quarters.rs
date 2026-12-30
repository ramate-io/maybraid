//! Photograph generated districts on a streamed Discovery site.
//! cargo run -p maybraid-world-playground --example quarters -- OUT [seed] [view ...]
#[path = "quarters/shells.rs"]
mod shells;
use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot},
};
use building_shaders::{
	UrbanSurfaceMaterial, RECIPE_FABRIC, RECIPE_STONE, RECIPE_STUCCO, RECIPE_TERRACOTTA,
	RECIPE_WOOD,
};
use durham::{CascadeChunk, DurhamSurface};
use material_ref::MaterialRef;
use maybraid_gameplay::GameplayPlugin;
use maybraid_sky::{ShadowQuality, SkyClock};
use maybraid_world::{player_spawn_xz, WorldPlugin};
use std::{
	collections::{HashMap, VecDeque},
	path::{Path, PathBuf},
	time::Duration,
};
use urbanization_developments::quarters::{Form, Quarter, QuarterKind, View};
use world_player::PlaygroundMode;

#[derive(Resource)]
struct Study {
	site: Transform,
	output: PathBuf,
	queue: VecDeque<(QuarterKind, Quarter)>,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let mut args = std::env::args().skip(1);
	let output = PathBuf::from(args.next().ok_or("expected output directory")?);
	std::fs::create_dir_all(&output)?;
	let seed = args.next().map(|v| v.parse()).transpose()?.unwrap_or(73);
	let selected: Vec<_> = args.collect();
	let mut queue = VecDeque::new();
	for kind in [
		QuarterKind::Meridian,
		QuarterKind::Eclipse,
		QuarterKind::Exchange,
		QuarterKind::Sanctuary,
		QuarterKind::PalmCourt,
	] {
		let mut q = Quarter::generate(kind, seed);
		q.views.retain(|v| selected.is_empty() || selected.iter().any(|n| n == v.name));
		if !q.views.is_empty() {
			queue.push_back((kind, q));
		}
	}
	if queue.is_empty() {
		return Err("no matching views".into());
	}
	let (x, z) = (21642., 20784.);
	let assets = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets");
	App::new()
		.insert_resource(Study { site: Transform::from_xyz(x, 0., z), output, queue })
		.insert_resource(chico::hcsg::ForestClearings(vec![Rect::new(
			21522., 20676., 21768., 20902.,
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
					primary_window: Some(Window { resolution: (1280, 800).into(), ..default() }),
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

fn rgb(n: u32) -> Color {
	Color::srgb_u8((n >> 16) as u8, (n >> 8) as u8, n as u8)
}

fn shape(form: Form) -> Mesh {
	match form {
		Form::Block => Cuboid::default().into(),
		Form::Blade => shells::shell(true),
		Form::Boulder => shells::shell(false),
		Form::Sail(rise) => shells::sail(rise as f32 / 100.),
		Form::Ring(tube) => {
			let r = tube as f32 / 1000.;
			Torus::new(1. - r, 1. + r)
				.mesh()
				.major_resolution(48)
				.minor_resolution(10)
				.build()
		}
		Form::Ellipsoid => Sphere::new(1.).mesh().uv(24, 14),
		Form::Frustum(top) => {
			ConicalFrustum { radius_top: top as f32 / 1000., radius_bottom: 1., height: 1. }
				.mesh()
				.resolution(24)
				.build()
		}
	}
}

#[derive(bevy::ecs::system::SystemParam)]
struct Kit<'w> {
	meshes: ResMut<'w, Assets<Mesh>>,
	surfaces: ResMut<'w, Assets<UrbanSurfaceMaterial>>,
	luminous: ResMut<'w, Assets<StandardMaterial>>,
}
impl Kit<'_> {
	fn place(&mut self, commands: &mut Commands, site: Transform, q: &Quarter) -> Entity {
		let mut meshes = HashMap::new();
		let mut surfaces = HashMap::new();
		let mut lights = HashMap::new();
		let root = commands.spawn((site, Visibility::default())).id();
		for p in &q.parts {
			let mesh = meshes.entry(p.form).or_insert_with(|| self.meshes.add(shape(p.form)));
			let mut entity = commands.spawn((
				ChildOf(root),
				Mesh3d(mesh.clone()),
				Transform { translation: p.center, scale: p.scale, rotation: p.rotation },
			));
			let kind = p.finish >> 24;
			let base = rgb(p.finish);
			if kind == 5 {
				let handle = lights.entry(p.finish).or_insert_with(|| {
					self.luminous.add(StandardMaterial {
						base_color: base,
						emissive: base.to_linear() * 5.,
						..default()
					})
				});
				entity.insert(MeshMaterial3d(handle.clone()));
			} else {
				let handle = surfaces.entry(p.finish).or_insert_with(|| {
					let recipe = match kind {
						1 => RECIPE_STONE,
						2 => RECIPE_WOOD,
						3 => RECIPE_TERRACOTTA,
						4 => RECIPE_FABRIC,
						_ => RECIPE_STUCCO,
					};
					let accent = if kind == 4 {
						rgb(0xffdf87)
					} else {
						Color::from(base.to_linear() * 0.63)
					};
					self.surfaces.add(UrbanSurfaceMaterial::from_material_ref(
						&MaterialRef::named(recipe).with_palette([base, accent]),
					))
				});
				entity.insert(MeshMaterial3d(handle.clone()));
			}
		}
		for lamp in &q.lamps {
			commands.spawn((
				ChildOf(root),
				Transform::from_translation(lamp.at),
				PointLight {
					color: rgb(lamp.color),
					intensity: lamp.intensity,
					range: lamp.range,
					..default()
				},
			));
		}
		root
	}
}

#[derive(Default)]
struct Capture {
	frame: u32,
	drawn: u32,
	root: Option<Entity>,
	views: VecDeque<View>,
}

fn compose(
	mut commands: Commands,
	mut cameras: Query<(&mut Transform, &mut Camera, &mut Projection), With<Camera3d>>,
	ground: DurhamSurface,
	mut clock: ResMut<SkyClock>,
	tiles: Query<Has<Mesh3d>, With<CascadeChunk>>,
	mut study: ResMut<Study>,
	mut capture: Local<Capture>,
	mut kit: Kit,
	mut exit: MessageWriter<AppExit>,
) {
	let Ok((mut t, mut camera, mut proj)) = cameras.single_mut() else {
		return;
	};
	capture.frame += 1;
	if capture.frame > 1000 {
		exit.write(AppExit::error());
		return;
	}
	clock.phase = 0.39;
	clock.paused = true;
	let ready = tiles.iter().filter(|v| *v).count();
	let center = study.site.translation.xz();
	if capture.root.is_none() {
		camera.is_active = false;
		let height = ground.composed_height_at(center);
		if capture.frame % 40 == 1 {
			eprintln!("{} {ready} tiles {height:?}", capture.frame);
		}

		study.site.translation.y = height.unwrap_or(-400.) + 1.;
		*t = study.site * Transform::from_xyz(35., 35., 55.).looking_at(Vec3::ZERO, Vec3::Y);
		if capture.frame < 126 || ready < 105 || height.is_none() {
			return;
		}
	}
	if capture.views.is_empty() {
		let Some((kind, mut q)) = study.queue.pop_front() else {
			exit.write(AppExit::Success);
			return;
		};

		// Three surveyed sites from the same valley. Wait for all terrain
		// samples before accepting a pad. Use the high side as street datum
		// and extend the masonry footings into the downhill bank.
		let (x, z, yaw) = match kind {
			QuarterKind::Exchange => (21618., 20762., 0.73),
			QuarterKind::Meridian | QuarterKind::Eclipse | QuarterKind::Sanctuary => {
				(21660., 20780., 1.14)
			}
			QuarterKind::PalmCourt => (21636., 20792., 0.),
		};
		let mut site = Transform::from_xyz(x, 0., z).with_rotation(Quat::from_rotation_y(yaw));
		let half = kind.foundation();
		let mut high = f32::NEG_INFINITY;
		let mut low = f32::INFINITY;
		for row in -16..=16 {
			for col in -16..=16 {
				let p = site
					.transform_point(Vec3::new(
						half.x * col as f32 / 16.,
						0.,
						half.y * row as f32 / 16.,
					))
					.xz();
				let (Some(y), Ok(water)) =
					(ground.composed_height_at(p), ground.water_column_at(p))
				else {
					study.queue.push_front((kind, q));
					return;
				};
				if water.is_some() {
					eprintln!("Wet site {kind:?} at {p:?}");
					exit.write(AppExit::error());
					return;
				}
				high = high.max(y);
				low = low.min(y);
			}
		}
		site.translation.y = high + 0.46;
		for p in &mut q.parts {
			if p.form == Form::Block
				&& p.rotation == Quat::IDENTITY
				&& p.scale.x >= 3.
				&& p.center.y < -1.5
			{
				let base = p.center.y - p.scale.y * 0.5;
				let extra = (site.translation.y + base - low + 0.5).max(0.);
				p.scale.y += extra;
				p.center.y -= extra * 0.5;
			}
		}
		study.site = site;
		if let Some(root) = capture.root.take() {
			commands.entity(root).despawn();
		}
		capture.root = Some(kit.place(&mut commands, study.site, &q));
		capture.views = q.views.into();
		capture.drawn = 0;
		eprintln!("Placed {} parts at {:?}", q.parts.len(), study.site);
	}
	let view = capture.views[0];
	*t = study.site * Transform::from_translation(view.eye).looking_at(view.target, Vec3::Y);
	if let Projection::Perspective(p) = proj.as_mut() {
		p.fov = view.fov;
	}
	camera.is_active = true;
	capture.drawn += 1;
	eprintln!("{} {} {ready}/{}", view.name, capture.drawn, tiles.iter().count());
	if capture.drawn == 6 {
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(study.output.join(format!("{}.png", view.name))));
	}
	if capture.drawn >= 9 {
		capture.views.pop_front();
		capture.drawn = 2;
	}
}
