//! Isolated trail comparisons and a live Les Halles duel using the same renderer.
//! See the firing range README for capture commands.

use std::path::{Path, PathBuf};
use std::time::Duration;

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot};
use bevy::render::RenderPlugin;
use bevy::time::TimeUpdateStrategy;
use clap::{Parser, ValueEnum};
use firearms::{
	FirearmWeaponSystems, LaserFamily, LaserPalette, LaserStyle, LaserTrailPlugin,
	LaserTrailPreview, WeaponTrigger,
};
use firing_range_playground::{FiringRangePlugin, LaserDuel};
use maybraid_virtual_pad_controller::PadHidPlugins;
use player_camera::{CameraController, CameraPov};

const FPS: f32 = 30.;
const CYCLE: f32 = 3.;
const RELEASE: f32 = 2.4;

#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
enum Study {
	Catalog,
	Close,
	Sweep,
	Contact,
	Salvo,
	Duel,
}

#[derive(Resource, Parser)]
struct Options {
	#[arg(value_enum, default_value = "catalog")]
	study: Study,
	/// Reference palette for a single trail or the player.
	#[arg(long, value_enum, default_value = "braid")]
	family: LaserFamily,
	/// One pigment or a flowing combination of colors.
	#[arg(long, value_enum, default_value = "multicolor")]
	palette: LaserPalette,
	/// Opponent's palette in the live duel.
	#[arg(long, value_enum, default_value = "arc")]
	npc: LaserFamily,
	#[arg(long)]
	first_person: bool,
	/// Sustained beams in the salvo study.
	#[arg(long, default_value_t = 12, value_parser = clap::value_parser!(u32).range(1..=128))]
	count: u32,
	/// Use a high-key backdrop for the isolated studies.
	#[arg(long)]
	bright: bool,
	#[arg(long, default_value_t = 1280, value_parser = clap::value_parser!(u32).range(320..=7680))]
	width: u32,
	/// Write one PNG and exit.
	#[arg(long, conflicts_with = "sequence")]
	capture: Option<PathBuf>,
	/// Zero-based frame for a single capture, at 30 fps.
	#[arg(long, default_value_t = 45)]
	frame: u32,
	/// Write a PNG sequence at 30 fps and exit.
	#[arg(long)]
	sequence: Option<PathBuf>,
	#[arg(long, default_value_t = 90, value_parser = clap::value_parser!(u32).range(1..))]
	frames: u32,
	/// Unrecorded frames for shader compilation and scene assembly.
	#[arg(long, default_value_t = 12)]
	warmup: u32,
}

fn main() -> std::io::Result<()> {
	let options = Options::parse();
	let recording = options.capture.is_some() || options.sequence.is_some();
	let mut app = App::new();
	app.add_plugins(
		DefaultPlugins
			.set(WindowPlugin {
				primary_window: Some(Window {
					title: "Maybraid · Laser trails".into(),
					resolution: (options.width, options.width * 9 / 16).into(),
					..default()
				}),
				..default()
			})
			.set(RenderPlugin { synchronous_pipeline_compilation: recording, ..default() })
			.set(AssetPlugin {
				file_path: Path::new(env!("CARGO_MANIFEST_DIR"))
					.join("../../assets")
					.to_string_lossy()
					.into(),
				..default()
			})
			.with_pad_hid(),
	);
	if recording {
		if let Some(dir) =
			options.sequence.as_deref().or_else(|| options.capture.as_deref()?.parent())
		{
			std::fs::create_dir_all(dir)?;
		}
		app.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f32(1. / FPS)))
			.init_resource::<Take>()
			.add_systems(Last, capture);
	}
	if options.study == Study::Duel {
		app.insert_resource(LaserDuel {
			player: LaserStyle::preset(options.family).with_palette(options.palette),
			npc: LaserStyle::preset(options.npc).with_palette(options.palette),
		})
		.add_plugins(FiringRangePlugin)
		.insert_resource(game_commands::GameCommandDrawerVisible(false))
		.insert_resource(GlobalAmbientLight { brightness: 580., ..default() })
		.add_systems(PreUpdate, frame_duel);
		if recording {
			app.insert_resource(combat_hud::CombatHudVisible(false))
				.add_systems(PreUpdate, prepare_cast)
				.add_systems(PostUpdate, pull_trigger.before(FirearmWeaponSystems::Fire));
		}
	} else {
		app.add_plugins(LaserTrailPlugin)
			.add_systems(Startup, studio)
			.add_systems(Update, animate);
	}
	app.insert_resource(options).run();
	Ok(())
}

fn frame_duel(
	options: Res<Options>,
	spawn: Res<les_halles_arena::LesHallesSpawn>,
	mut views: Query<
		(&mut CameraController, &mut player_camera::FollowCamera),
		Added<CameraController>,
	>,
) {
	let target = spawn.npc - spawn.player;
	for (mut view, mut follow) in &mut views {
		view.yaw = player::yaw_xz(-target) - 0.04;
		if options.first_person {
			view.pov = CameraPov::FirstPerson;
			view.pitch = -0.04;
		} else {
			follow.shoulder_offset = 1.05;
		}
	}
}

// A normal duel can end after four hits, before either beam has finished extending.
// Give the recorded subjects enough HP for a full cycle without changing either weapon.
fn prepare_cast(
	mut actors: Query<
		&mut damage::Health,
		(With<firing_range_playground::FreeForAllBody>, Added<damage::Health>),
	>,
) {
	for mut health in &mut actors {
		*health = damage::Health::from_max(1000.);
	}
}

fn pull_trigger(
	options: Res<Options>,
	take: Res<Take>,
	players: Query<&firearm_user::FirearmUser, With<player::Player>>,
	mut triggers: Query<&mut WeaponTrigger>,
) {
	for player in &players {
		if let Ok(mut trigger) = triggers.get_mut(player.held) {
			trigger.0 = take.tick >= options.warmup && take.time(&options) % CYCLE < RELEASE;
		}
	}
}

#[derive(Resource, Default)]
struct Take {
	tick: u32,
}

impl Take {
	fn time(&self, options: &Options) -> f32 {
		self.tick.saturating_sub(options.warmup) as f32 / FPS
	}
}

// Queue at most one readback per rendered frame. All screenshots must finish before exit.
fn capture(
	mut commands: Commands,
	mut take: ResMut<Take>,
	options: Res<Options>,
	pending: Query<(), With<Screenshot>>,
	mut exit: MessageWriter<AppExit>,
) {
	let frame = take.tick.checked_sub(options.warmup);
	take.tick += 1;
	let Some(frame) = frame else { return };
	let path = if let Some(dir) = &options.sequence {
		(frame < options.frames).then(|| dir.join(format!("{frame:04}.png")))
	} else if frame < options.frame {
		return;
	} else {
		options.capture.clone().filter(|_| frame == options.frame)
	};
	if let Some(path) = path {
		commands.spawn(Screenshot::primary_window()).observe(save_to_disk(path));
	} else if pending.is_empty() {
		exit.write(AppExit::Success);
	}
}

fn studio(
	mut commands: Commands,
	options: Res<Options>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
) {
	// At z=0 the catalog occupies 16 × 9 world units. Use perspective as in gameplay.
	let distance = match options.study {
		Study::Close => 5.,
		Study::Contact | Study::Sweep => 7.5,
		_ => 10.,
	};
	commands.spawn((
		Camera3d::default(),
		Projection::Perspective(PerspectiveProjection { fov: 2. * 0.45_f32.atan(), ..default() }),
		Transform::from_xyz(0., 0., distance),
	));
	let (top, bottom): ([f32; 4], [f32; 4]) = if options.bright {
		([0.95, 0.91, 0.76, 1.], [0.38, 0.57, 0.48, 1.])
	} else {
		([0.014, 0.021, 0.049, 1.], [0.002, 0.003, 0.009, 1.])
	};
	let backdrop = Mesh::from(Rectangle::new(22., 12.))
		.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, vec![top, top, bottom, bottom]);
	commands.spawn((
		Mesh3d(meshes.add(backdrop)),
		MeshMaterial3d(materials.add(StandardMaterial { unlit: true, ..default() })),
		Transform::from_xyz(0., 0., -2.),
	));
	if options.study == Study::Catalog {
		for (i, family) in LaserFamily::ALL.into_iter().enumerate() {
			commands.spawn((
				Text::new(format!("{family:?}")),
				TextFont::from_font_size(FontSize::Vh(3.1)),
				TextColor(if options.bright {
					Color::BLACK
				} else {
					Color::srgb(0.83, 0.88, 0.97)
				}),
				Node {
					position_type: PositionType::Absolute,
					left: percent(5.),
					top: percent(9.67 + 15.33 * i as f32),
					..default()
				},
			));
		}
	}
	if options.study == Study::Contact {
		// Edge-on shield and raised floor. The live duel uses the actual bore query.
		commands.spawn((
			DirectionalLight { illuminance: 3500., ..default() },
			Transform::from_xyz(-3., 5., 4.).looking_at(Vec3::ZERO, Vec3::Y),
		));
		commands.spawn((
			Mesh3d(meshes.add(Cuboid::new(16., 2., 5.))),
			MeshMaterial3d(materials.add(Color::srgb(0.36, 0.41, 0.45))),
			Transform::from_xyz(0., -3., 0.),
		));
		commands.spawn((
			Mesh3d(meshes.add(Cylinder::new(1.5, 0.12))),
			MeshMaterial3d(materials.add(StandardMaterial {
				base_color: Color::srgba(0.21, 0.74, 1., 0.47),
				alpha_mode: AlphaMode::Blend,
				unlit: true,
				..default()
			})),
			Transform::from_xyz(4.06, 1., 0.)
				.with_rotation(Quat::from_rotation_arc(Vec3::Y, Vec3::X)),
		));
	}
}

#[derive(Component)]
struct Lane(u32);

fn animate(
	mut commands: Commands,
	options: Res<Options>,
	time: Res<Time>,
	take: Option<Res<Take>>,
	mut beams: Query<(Entity, &Lane, &mut LaserTrailPreview)>,
) {
	let elapsed = take.map_or_else(|| time.elapsed_secs(), |take| take.time(&options));
	let age = if options.study == Study::Salvo { 1. + elapsed } else { elapsed % CYCLE };
	if options.study != Study::Salvo && age >= RELEASE {
		for (entity, _, _) in &beams {
			commands.entity(entity).despawn();
		}
		return;
	}
	if beams.is_empty() {
		let count = match options.study {
			Study::Catalog => LaserFamily::ALL.len() as u32,
			Study::Salvo => options.count,
			Study::Contact => 2,
			_ => 1,
		};
		for i in 0..count {
			let family = match options.study {
				Study::Catalog | Study::Salvo => {
					LaserFamily::ALL[i as usize % LaserFamily::ALL.len()]
				}
				_ => options.family,
			};
			let lane = Lane(i);
			commands.spawn((
				lane.pose(&options, age),
				LaserStyle::preset(family).with_palette(options.palette),
				lane,
			));
		}
	}
	for (_, lane, mut beam) in &mut beams {
		*beam = lane.pose(&options, age);
	}
}

impl Lane {
	fn pose(&self, options: &Options, age: f32) -> LaserTrailPreview {
		let i = self.0 as f32;
		let (start, target) = match options.study {
			Study::Catalog => {
				let y = (2.5 - i) * 1.38;
				(Vec3::new(-5.2, y, 0.), Vec3::new(7., y, 0.))
			}
			Study::Close => (Vec3::new(-3.4, -0.85, 0.), Vec3::new(3.4, 0.85, 0.)),
			Study::Sweep => {
				let sway = (age * 5.5).sin();
				(Vec3::new(-4.8, sway * 0.28, 0.), Vec3::new(4.8, sway * 2.3, 0.))
			}
			Study::Contact if self.0 == 0 => (Vec3::new(-4.9, 1., 0.), Vec3::new(4., 1., 0.)),
			Study::Contact => (Vec3::new(-4.9, 0., 0.), Vec3::new(1.5, -2., 0.)),
			Study::Salvo => {
				let y = 7.2 * ((i + 0.5) / options.count as f32 - 0.5);
				let z = (i * 1.8).sin();
				(Vec3::new(-6.5, y, z), Vec3::new(6.5, -0.55 * y, z))
			}
			Study::Duel => unreachable!("the duel uses live weapons"),
		};
		let growth = (age / 0.6).clamp(0.002, 1.);
		LaserTrailPreview {
			start,
			end: start.lerp(target, growth),
			age,
			radius: 0.07,
			contact: options.study == Study::Contact && growth >= 1.,
			released: false,
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn contact_waits_for_the_tip_to_reach_the_surface() -> Result<(), clap::Error> {
		let options = Options::try_parse_from(["laser_trails", "contact"])?;
		for lane in [Lane(0), Lane(1)] {
			let extending = lane.pose(&options, 0.3);
			let reached = lane.pose(&options, 0.6);
			assert!(!extending.contact);
			assert!(reached.contact);
			assert!(extending.end.distance(reached.start.lerp(reached.end, 0.5)) < 1e-5);
			assert_eq!(reached.end, lane.pose(&options, 2.).end);
		}
		Ok(())
	}

	#[test]
	fn catalog_retires_all_sources_and_repeats_the_same_families() -> Result<(), clap::Error> {
		let options = Options::try_parse_from(["laser_trails", "catalog", "--warmup", "0"])?;
		let mut app = App::new();
		app.insert_resource(options)
			.insert_resource(Time::<()>::default())
			.init_resource::<Take>()
			.add_systems(Update, animate);
		for tick in [0, 72, 90] {
			app.world_mut().resource_mut::<Take>().tick = tick;
			app.update();
			let mut lanes = app.world_mut().query::<(&Lane, &LaserStyle)>();
			let live = lanes.iter(app.world()).count();
			assert_eq!(live, if tick == 72 { 0 } else { LaserFamily::ALL.len() });
			for (lane, style) in lanes.iter(app.world()) {
				assert_eq!(style.family, LaserFamily::ALL[lane.0 as usize]);
			}
		}
		Ok(())
	}
}
