//! Native Surrealist smoke probe: volume + grains, independent clocks, cancellation and cleanup.
//! `cargo run -p vfx-playground --example surrealist_instances -- /tmp/surrealist-instances`
use bevy::render::view::screenshot::{Screenshot, ScreenshotCaptured, save_to_disk};
use bevy::{prelude::*, transform::TransformSystems};
use maybraid_vfx::{PackagedVolumeFlipbook, VfxInstance};
use std::{collections::BTreeMap, path::PathBuf, time::Instant};
use vfx_playground::{PlaygroundCommand, VfxPlaygroundPlugin};
#[derive(Component)]
struct Placed;
struct Capture {
	size: UVec2,
	rgba: Vec<u8>,
}
#[derive(Resource)]
struct Probe {
	stage: u32,
	frames: u32,
	dir: PathBuf,
	other: Entity,
	natural_seen: bool,
	captured: bool,
	settle_at: Instant,
	captures: BTreeMap<u32, Capture>,
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
	let dir = PathBuf::from(std::env::args().nth(1).ok_or("output required")?);
	std::fs::create_dir_all(&dir)?;
	for name in (1..=4).map(|stage| format!("stage-{stage}.png")).chain(["result.txt".into()]) {
		if let Err(error) = std::fs::remove_file(dir.join(name)) {
			if error.kind() != std::io::ErrorKind::NotFound {
				return Err(error.into());
			}
		}
	}
	let mut app = App::new();
	app.add_plugins(
		DefaultPlugins
			.set(AssetPlugin {
				file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(),
				..default()
			})
			.set(WindowPlugin {
				primary_window: Some(Window { resolution: (960, 540).into(), ..default() }),
				..default()
			}),
	)
	.add_plugins(VfxPlaygroundPlugin)
	.insert_resource(game_commands::ui::GameCommandDrawerVisible(false));
	let other = app.world_mut().spawn(Name::new("unrelated sentinel")).id();
	let result = app
		.insert_resource(Probe {
			stage: 0,
			frames: 0,
			dir: dir.clone(),
			other,
			natural_seen: false,
			captured: false,
			settle_at: Instant::now(),
			captures: BTreeMap::new(),
		})
		.add_systems(Startup, start)
		.add_systems(Update, probe)
		.add_systems(PostUpdate, place.before(TransformSystems::Propagate))
		.run();
	if result.is_error() || !dir.join("result.txt").is_file() {
		return Err("Surrealist native probe failed or exited before completing its checks".into());
	}
	Ok(())
}
fn start(mut commands: Commands) {
	for playback in [0.8, 1.2] {
		PlaygroundCommand::Show {
			effect: "surrealist-dust".into(),
			scale: 1.,
			intensity: 1.,
			distance: 0.,
			seed: Some(13),
			playback,
		}
		.react(&mut commands, &mut String::new());
	}
	PlaygroundCommand::Noloop.react(&mut commands, &mut String::new());
}
fn place(
	mut commands: Commands,
	mut roots: Query<(Entity, &VfxInstance, &mut Transform), Without<Placed>>,
	mut camera: Query<&mut Transform, (With<Camera3d>, Without<VfxInstance>)>,
) {
	for (e, i, mut t) in &mut roots {
		let sign = if i.playback < 1. { -1. } else { 1. };
		*t = Transform::from_xyz(sign * 1.6, 0., 2.5 + sign * 0.5)
			.with_rotation(Quat::from_rotation_y(sign * 0.5))
			.with_scale(Vec3::splat(0.7));
		commands.entity(e).insert(Placed);
	}
	for mut t in &mut camera {
		*t = Transform::from_xyz(3.8, 3.4, 7.).looking_at(Vec3::new(0.0, 0.3, 2.5), Vec3::Y);
	}
}
fn probe(
	mut commands: Commands,
	mut p: ResMut<Probe>,
	roots: Query<(Entity, &VfxInstance, &GlobalTransform)>,
	members: Query<&maybraid_vfx::membership::VfxMemberOf>,
	mut time: ResMut<Time<Virtual>>,
	assets: Res<Assets<PackagedVolumeFlipbook>>,
	images: Res<Assets<Image>>,
	volumes: Res<Assets<maybraid_vfx::VolumeFlipbookMaterial>>,
	meshes: Res<Assets<Mesh>>,
	mut exit: MessageWriter<AppExit>,
) {
	if p.settle_at.elapsed().as_secs() > 90 {
		eprintln!("Surrealist probe timed out in stage {}", p.stage);
		exit.write(AppExit::error());
		return;
	}
	if p.stage == 0 {
		// At 1.5 reference seconds the faster instance has a developed cloud
		// and its last grain burst is active; the slower instance is near 1.0s.
		// Capturing the first few frames only exercises tiny nascent puffs.
		if roots.iter().count() == 2
			&& roots.iter().all(|(_, i, _)| i.armed)
			&& roots.iter().any(|(_, i, _)| i.age >= 1.5)
		{
			time.pause();
			p.stage = 1;
			p.frames = 0;
			p.settle_at = Instant::now();
		}
		return;
	}
	if p.stage >= 5 {
		p.frames += 1;
		if p.frames >= 30 {
			if let Err(error) = std::fs::write(
				p.dir.join("result.txt"),
				"PASS: visible effect, independent instances, cancellation, expiry, material release\n",
			) {
				eprintln!("cannot save probe result: {error}");
				exit.write(AppExit::error());
			} else {
				exit.write(AppExit::Success);
			}
		}
		return;
	}
	if p.stage == 4 {
		p.natural_seen |= roots.iter().any(|(_, i, _)| i.armed);
		if !p.natural_seen || !roots.is_empty() {
			return;
		}
	}
	p.frames += 1;
	if !p.captured {
		if p.frames < 20 || p.settle_at.elapsed().as_secs_f32() < 3.0 {
			return;
		}
		let state = format!(
			"stage={} instances={} volume_assets={} images={} volume_materials={} meshes={} ages={:?} transforms={:?}\n",
			p.stage,
			roots.iter().count(),
			assets.len(),
			images.len(),
			volumes.len(),
			meshes.len(),
			roots.iter().map(|(_, i, _)| i.age).collect::<Vec<_>>(),
			roots.iter().map(|(_, _, t)| t.to_matrix().to_cols_array()).collect::<Vec<_>>()
		);
		if let Err(e) = std::fs::write(p.dir.join(format!("state-{}.txt", p.stage)), state) {
			eprintln!("{e}");
			exit.write(AppExit::error());
			return;
		}
		let stage = p.stage;
		let path = p.dir.join(format!("stage-{stage}.png"));
		let mut save = save_to_disk(path.clone());
		commands.spawn(Screenshot::primary_window()).observe(
			move |event: On<ScreenshotCaptured>,
			      mut probe: ResMut<Probe>,
			      mut exit: MessageWriter<AppExit>| {
				let image = event.image.clone();
				save(event);
				if !path.metadata().is_ok_and(|metadata| metadata.len() > 0) {
					eprintln!("screenshot could not be saved: {}", path.display());
					exit.write(AppExit::error());
					return;
				}
				match image.try_into_dynamic() {
					Ok(image) => {
						let image = image.to_rgba8();
						probe.captures.insert(
							stage,
							Capture {
								size: UVec2::new(image.width(), image.height()),
								rgba: image.into_raw(),
							},
						);
					}
					Err(error) => {
						eprintln!("screenshot conversion failed: {error:?}");
						exit.write(AppExit::error());
					}
				}
			},
		);

		// Readback must capture this state before any cancellation is queued.
		p.captured = true;
		p.frames = 0;
		return;
	}
	if p.frames < 5 || !p.captures.contains_key(&p.stage) {
		return;
	}
	match p.stage {
		1 => {
			if assets.len() != 1 {
				eprintln!("concurrent instances should share one volume asset");
				exit.write(AppExit::error());
				return;
			}
			let ages: Vec<_> = roots.iter().map(|(_, i, _)| i.age).collect();
			if ages.len() != 2 || (ages[0] - ages[1]).abs() < 0.01 {
				eprintln!("instances did not keep independent playback clocks: {ages:?}");
				exit.write(AppExit::error());
				return;
			}
			if let Some((e, _, _)) = roots.iter().next() {
				commands.entity(e).try_despawn();
			}
		}
		2 => {
			if roots.iter().count() != 1 {
				eprintln!("cancelling one instance affected its sibling");
				exit.write(AppExit::error());
				return;
			}
			for (e, _, _) in &roots {
				commands.entity(e).try_despawn();
			}
		}
		3 => {
			let visible = p.captures.get(&1).ok_or("missing active capture");
			let baseline = p.captures.get(&3).ok_or("missing baseline capture");
			let changed = match (visible, baseline) {
				(Ok(a), Ok(b)) if a.size == b.size => {
					// Exclude the left inspector and top command UI. A rendered cloud
					// must change at least 1,000 scene pixels relative to cancellation.
					let mut changed = 0;
					for y in a.size.y / 4..a.size.y * 3 / 4 {
						for x in a.size.x * 2 / 5..a.size.x * 4 / 5 {
							let offset = ((y * a.size.x + x) * 4) as usize;
							if (0..3).any(|channel| {
								a.rgba[offset + channel].abs_diff(b.rgba[offset + channel]) > 8
							}) {
								changed += 1;
							}
						}
					}
					changed
				}
				_ => 0,
			};
			if changed < 1_000 {
				eprintln!(
					"active capture did not contain a visible effect: only {changed} changed scene pixels"
				);
				exit.write(AppExit::error());
				return;
			}
			if !roots.is_empty() || !members.is_empty() {
				exit.write(AppExit::error());
				return;
			}
			commands.entity(p.other).insert(Name::new("unrelated sentinel survived"));
			time.unpause();
			PlaygroundCommand::Show {
				effect: "surrealist-dust".into(),
				scale: 1.,
				intensity: 1.,
				distance: 0.,
				seed: Some(13),
				playback: 1.,
			}
			.react(&mut commands, &mut String::new());
			PlaygroundCommand::Noloop.react(&mut commands, &mut String::new());
		}
		4 => {
			if !volumes.is_empty() || !members.is_empty() {
				exit.write(AppExit::error());
				return;
			}
		}
		_ => {
			exit.write(AppExit::Success);
		}
	}
	p.stage += 1;
	p.frames = 0;
	p.captured = false;
	p.settle_at = Instant::now();
}
