//! Native cartoon probe: two clocks, shared geometry, isolated materials, cancellation and expiry.
//! `cargo run -p vfx-playground --example cartoon_instances -- /tmp/cartoon-probe`
use bevy::{
	core_pipeline::prepass::{DepthPrepass, NormalPrepass},
	prelude::*,
	render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured},
};
use maybraid_vfx::{
	membership::VfxMemberOf, spawn_vfx, CartoonDust, EffectRecipe, ToonDissolveMaterial,
	VfxInstance, VfxPlugin, VfxSpawn,
};
use std::{collections::HashSet, path::PathBuf, time::Instant};

#[derive(Resource)]
struct Probe {
	dir: PathBuf,
	started: Instant,
	settled: Instant,
	roots: [Entity; 2],
	sentinel: Entity,
	natural: Option<Entity>,
	natural_seen: bool,
	stage: u8,
	frames: u32,
	captured: bool,
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let dir = PathBuf::from(std::env::args().nth(1).ok_or("output directory required")?);
	std::fs::create_dir_all(&dir)?;
	for name in ["cartoon-instances.png", "result.txt"] {
		if let Err(error) = std::fs::remove_file(dir.join(name)) {
			if error.kind() != std::io::ErrorKind::NotFound {
				return Err(error.into());
			}
		}
	}
	let probe_dir = dir.clone();
	let result = App::new()
		.add_plugins(DefaultPlugins.set(AssetPlugin {
			file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(),
			..default()
		}))
		.add_plugins(VfxPlugin)
		.insert_resource(bevy::winit::WinitSettings::continuous())
		.insert_resource(ClearColor(Color::srgb(0.08, 0.10, 0.13)))
		.add_systems(Startup, move |mut commands: Commands| {
			commands.spawn((
				Camera3d::default(),
				DepthPrepass,
				NormalPrepass,
				Transform::from_xyz(3.2, 2.7, 5.8).looking_at(Vec3::new(0.0, 0.15, 0.0), Vec3::Y),
			));
			let definition = CartoonDust::default().effect_definition();
			let roots = [0.8, 1.2].map(|playback| {
				let root = spawn_vfx(
					&mut commands,
					&definition,
					VfxSpawn { seed: Some(13), playback, ..default() },
				);
				let sign = if playback < 1.0 { -1.0 } else { 1.0 };
				commands.entity(root).insert(
					Transform::from_xyz(sign * 1.15, 0.0, sign * 0.3)
						.with_rotation(Quat::from_rotation_y(sign * 0.5))
						.with_scale(Vec3::new(0.9, 1.1, 0.8)),
				);
				root
			});
			let sentinel = commands.spawn(Name::new("unrelated sentinel")).id();
			commands.insert_resource(Probe {
				dir: probe_dir.clone(),
				started: Instant::now(),
				settled: Instant::now(),
				roots,
				sentinel,
				natural: None,
				natural_seen: false,
				stage: 0,
				frames: 0,
				captured: false,
			});
		})
		.add_systems(Update, probe)
		.run();
	if result.is_error() || !dir.join("result.txt").is_file() {
		return Err("cartoon native probe failed or exited before completing its checks".into());
	}
	Ok(())
}

fn probe(
	mut commands: Commands,
	mut p: ResMut<Probe>,
	roots: Query<&VfxInstance>,
	members: Query<(&VfxMemberOf, Option<&Mesh3d>, Option<&MeshMaterial3d<ToonDissolveMaterial>>)>,
	bodies: Query<(&GlobalTransform, &Visibility), With<MeshMaterial3d<ToonDissolveMaterial>>>,
	entities: Query<()>,
	materials: Res<Assets<ToonDissolveMaterial>>,
	mut time: ResMut<Time<Virtual>>,
	mut exit: MessageWriter<AppExit>,
) -> Result {
	if p.started.elapsed().as_secs() > 120 {
		error!("cartoon probe timed out at stage {}", p.stage);
		exit.write(AppExit::error());
		return Ok(());
	}
	p.frames += 1;
	match p.stage {
		0 if roots.iter().count() == 2
			&& roots.iter().all(|r| r.armed)
			&& roots.iter().any(|r| r.age >= 0.35) =>
		{
			time.pause();
			p.settled = Instant::now();
			p.frames = 0;
			p.stage = 1;
		}
		1 if p.frames >= 20 && p.settled.elapsed().as_secs_f32() >= 3.0 => {
			let ages: Vec<_> = roots.iter().map(|r| r.age).collect();
			assert_eq!(ages.len(), 2);
			assert!((ages[0] - ages[1]).abs() > 0.01, "playback clocks must be independent");
			let mut surfaces = HashSet::new();
			let mut geometry = HashSet::new();
			for (_, mesh, material) in &members {
				if let Some(mesh) = mesh {
					geometry.insert(mesh.0.id());
				}
				if let Some(material) = material {
					surfaces.insert(material.0.id());
				}
			}
			assert_eq!(geometry.len(), 3, "mesh assets are shared");
			assert_eq!(surfaces.len(), 32, "surface state belongs to each body");
			let renderable = bodies
				.iter()
				.filter(|(transform, visibility)| {
					let scale = transform.to_scale_rotation_translation().0;
					**visibility != Visibility::Hidden
						&& scale.is_finite()
						&& scale.min_element() > 0.0
				})
				.count();
			assert!(renderable > 0, "birth curves must restore visible, nonzero mesh transforms");
			std::fs::write(
				p.dir.join("state.txt"),
				format!("ages={ages:?} meshes=3 materials=32 renderable={renderable}\n"),
			)?;
			let path = p.dir.join("cartoon-instances.png");
			if let Err(error) = std::fs::remove_file(&path) {
				if error.kind() != std::io::ErrorKind::NotFound {
					return Err(error.into());
				}
			}
			let mut save = save_to_disk(path.clone());
			commands.spawn(Screenshot::primary_window()).observe(
				move |event: On<ScreenshotCaptured>,
				      mut probe: ResMut<Probe>,
				      mut exit: MessageWriter<AppExit>| {
					let visible = event.image.clone().try_into_dynamic().is_ok_and(|image| {
						let image = image.to_rgba8();
						// The scene contains only clouds over a solid background. Ignore
						// tiny tone-mapping/dither differences from the corner pixel.
						let background = image.get_pixel(0, 0);
						image
							.pixels()
							.filter(|pixel| {
								(0..3)
									.any(|channel| pixel[channel].abs_diff(background[channel]) > 8)
							})
							.count() >= 256
					});
					save(event);
					if !path.metadata().is_ok_and(|metadata| metadata.len() > 0) {
						error!("cartoon screenshot could not be saved");
						exit.write(AppExit::error());
						return;
					}
					if !visible {
						// Asset readiness precedes render-pipeline readiness, especially on
						// software Vulkan. Keep the same paused pose and bounded deadline.
						warn!(
							"cartoon has not rendered visible geometry; retrying after more frames"
						);
						probe.stage = 1;
						probe.frames = 0;
						probe.settled = Instant::now();
						return;
					}
					probe.captured = true;
				},
			);
			p.stage = 2;
		}
		2 if p.captured => {
			commands.entity(p.roots[0]).try_despawn();
			p.stage = 3;
		}
		3 => {
			assert!(roots.get(p.roots[0]).is_err());
			assert!(roots.get(p.roots[1]).is_ok(), "cancellation must preserve sibling");
			assert!(members.iter().all(|(member, _, _)| member.root() != p.roots[0]));
			commands.entity(p.roots[1]).try_despawn();
			p.natural = Some(spawn_vfx(
				&mut commands,
				&CartoonDust::default().effect_definition(),
				VfxSpawn { seed: Some(13), ..default() },
			));
			time.unpause();
			p.stage = 4;
		}
		4 => {
			let armed = p.natural.and_then(|e| roots.get(e).ok()).is_some_and(|r| r.armed);
			p.natural_seen |= armed;
			if p.natural_seen && roots.is_empty() && members.is_empty() && materials.is_empty() {
				assert!(entities.get(p.sentinel).is_ok(), "unrelated entity must survive cleanup");
				std::fs::write(
					p.dir.join("result.txt"),
					"PASS: independent instances, cancellation, expiry, material release\n",
				)?;
				info!("CARTOON_PROBE_OK");
				exit.write(AppExit::Success);
				p.stage = 5;
			}
		}
		_ => {}
	}
	Ok(())
}
