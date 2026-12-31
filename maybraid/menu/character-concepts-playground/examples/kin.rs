//! Compare the opt-in Kin art on the game's actual fixed assemblies.
//!
//! `--motion --fit --frames /tmp/kin` writes a five-second 24 fps PNG sequence.
use std::path::PathBuf;
use std::time::Duration;

use bevy::prelude::*;
use bevy::render::view::screenshot::{save_to_disk, Screenshot, ScreenshotCaptured};
use character_rigs::Side;
use characters::{
	kin::{KinAnimated, KinPreview, KinPreviewPlugin},
	spawn_fixed_character_assembly, with_clothed_concept_recipe, AnimClip, AnimMailbox,
	AnimProgress, AnimRef, AnimRefRoot, CharacterHostsPlugin, CharacterMotionSystems,
	ConceptSpecies, ConceptSpeciesConfig, HiddenUntilSceneReady, MemberOf,
	PendingCharacterAssembly, StandaloneCharacterMaterialRefPlugin,
};
use clap::Parser;

const FPS: u32 = 24;
const FRAMES: u32 = FPS * 5;

#[derive(Component)]
struct Subject(ConceptSpecies);

#[derive(Resource, Parser)]
struct Review {
	/// Comma-separated concept labels. Motion defaults to braidman,hars,chupri.
	#[arg(long, value_delimiter = ',')]
	species: Vec<String>,
	#[arg(long, default_value_t=0, value_parser=clap::value_parser!(u8).range(0..3))]
	member: u8,
	/// Show the unchanged, animated production assemblies instead.
	#[arg(long)]
	stock: bool,
	/// Fit figures to equal display height for inspecting small species.
	#[arg(long)]
	fit: bool,
	/// Load all 84 meshes through the same Bevy loader before capture.
	#[arg(long)]
	verify: bool,
	/// Loop idle, locomotion and a species-specific action.
	#[arg(long)]
	motion: bool,
	/// Save 0000.png through 0119.png and exit. Implies --motion.
	#[arg(long, conflicts_with = "output")]
	frames: Option<PathBuf>,
	/// Save one PNG and exit. With --motion, sample the run.
	#[arg(long)]
	output: Option<PathBuf>,
}

fn main() -> AppExit {
	let mut review = Review::parse();
	review.motion |= review.frames.is_some();
	if review.species.is_empty() {
		let defaults = if review.motion {
			"braidman,hars,chupri"
		} else {
			"brodler,dui,lero,spibmom,tuberwaber"
		};
		review.species = defaults.split(',').map(String::from).collect();
	}
	for name in &review.species {
		if !ConceptSpecies::ALL.iter().any(|s| s.label() == name) {
			eprintln!("Unknown concept species {name}");
			std::process::exit(2);
		}
		if review.motion && !matches!(name.as_str(), "braidman" | "hars" | "chupri") {
			eprintln!("Kin motion supports braidman, hars and chupri (got {name})");
			std::process::exit(2);
		}
	}
	let mut app = App::new();
	if let Some(dir) = &review.frames {
		if let Err(err) = std::fs::create_dir_all(dir) {
			eprintln!("Cannot create {}: {err}", dir.display());
			return AppExit::error();
		}
		app.insert_resource(bevy::time::TimeUpdateStrategy::ManualDuration(
			Duration::from_secs_f64(1.0 / FPS as f64),
		));
	}
	app.insert_resource(review)
		.add_plugins(
			DefaultPlugins
				.set(bevy::render::RenderPlugin {
					synchronous_pipeline_compilation: true,
					..default()
				})
				.set(AssetPlugin {
					file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(),
					..default()
				})
				.set(WindowPlugin {
					primary_window: Some(Window {
						resolution: (1440, 680).into(),
						title: "Maybraid • Kin".into(),
						..default()
					}),
					..default()
				}),
		)
		.add_plugins((StandaloneCharacterMaterialRefPlugin, CharacterHostsPlugin, KinPreviewPlugin))
		.insert_resource(characters::DrawTerrainPitchProbes(false))
		.insert_resource(ClearColor(Color::srgb(0.952, 0.91, 0.824)))
		.add_systems(Startup, setup)
		.init_resource::<Reel>()
		.add_systems(Update, capture.before(CharacterMotionSystems::Anim))
		.run()
}

#[derive(Resource, Default)]
struct Preflight(Vec<Handle<Mesh>>);

fn setup(mut commands: Commands, assets: Res<AssetServer>, review: Res<Review>) {
	let mut checks = Preflight::default();
	if review.verify {
		for species in ConceptSpecies::ALL {
			for member in 0..3 {
				let path = KinPreview::path(*species, member);
				let label = GltfAssetLabel::Primitive { mesh: 0, primitive: 0 };
				checks.0.push(assets.load(label.from_asset(path)));
			}
		}
	}
	commands.insert_resource(checks);
	let mut cast = Vec::new();
	let mut width = 0.0_f32;
	let mut height = 0.0_f32;
	for name in &review.species {
		let Some(&species) = ConceptSpecies::ALL.iter().find(|s| s.label() == name) else {
			continue;
		};
		let config = ConceptSpeciesConfig::default_for(species);
		let hull = config.locomotion_capsule();
		let h = hull.half_height() + hull.preview_aabb().max.y;
		let scale = if review.fit { 2.0 / h } else { 1.0 };
		let (angle, span) = match name.as_str() {
			"croconot" => (0.74, 3.27),
			"grener" | "mistler" | "claber" | "thumplus" => (0.92, 2.62),
			"tapp" | "kispar" | "brenal" | "caole" => (0.85, 1.62),
			"lero" => (0.636, 1.45),
			"spibmom" | "hars" | "sonyak" | "ylter" | "chupri" | "lidder" => (0.73, 1.13),
			"wumbus" | "epiphant" | "kaller" | "kappler" => (0.35, 1.44),
			_ => (0.38, 0.82),
		};
		let (angle, span) = match (review.motion, species) {
			(true, ConceptSpecies::Braidman) => (1.18, 0.84),
			(true, ConceptSpecies::Hars) => (1.04, 1.18),
			(true, ConceptSpecies::Chupri) => (0.87, 0.92),
			_ => (angle, span),
		};
		let step = h * scale * span;
		cast.push((config, scale, width + step * 0.5, angle));
		width += step;
		height = height.max(h * scale);
	}
	for (config, scale, x, yaw) in cast {
		let hull = config.locomotion_capsule();
		let transform = Transform::from_xyz(x - width * 0.5, hull.half_height() * scale, 0.)
			.with_scale(Vec3::splat(scale))
			.with_rotation(Quat::from_rotation_y(yaw));
		let root = with_clothed_concept_recipe!(&config, recipe =>
            spawn_fixed_character_assembly(&mut commands, &recipe, transform));
		if review.motion {
			commands.entity(root).insert(Subject(config.species()));
		}
		if !review.stock {
			KinPreview::spawn(&mut commands, &assets, root, config.species(), review.member, hull);
		}
	}
	commands.spawn((
		Camera3d::default(),
		bevy::core_pipeline::tonemapping::Tonemapping::Linear,
		Projection::Orthographic(OrthographicProjection {
			scaling_mode: bevy::camera::ScalingMode::FixedVertical {
				viewport_height: (width * 0.49).max(height * 1.2),
			},
			..OrthographicProjection::default_3d()
		}),
		Transform::from_xyz(0., height * 0.5, 32.),
	));
	commands.spawn((
		DirectionalLight { illuminance: 9700., ..default() },
		Transform::from_xyz(-3., 5., 4.).looking_at(Vec3::ZERO, Vec3::Y),
	));
}

#[derive(Resource, Default)]
struct Reel {
	started: Option<Duration>,
	requested: u32,
	saved: u32,
}

// Sample the same clip coordinates for stock and Kin, including the idle across the loop.
// The motion plugin handles the crossfades, armature effects and bone publication.
fn sample(species: ConceptSpecies, frame: u32) -> (AnimClip, f32) {
	use ConceptSpecies::{Braidman, Chupri, Hars};
	let seconds = |start: u32| (frame - start) as f32 / FPS as f32;
	match (species, frame) {
		(Hars, 18..54) => (AnimClip::quadruped_run(), seconds(18)),
		(_, 18..54) => (AnimClip::walk(), seconds(18) * AnimClip::walk().default_speed()),
		(Hars, 54..90) => (AnimClip::gallop(), seconds(54) * 1.5),
		(_, 54..90) => (AnimClip::run(), seconds(54) * AnimClip::run().default_speed()),
		(Braidman, 90..114) => (AnimClip::victory_wave(Side::Left), seconds(90)),
		(Hars, 90..114) => (AnimClip::leap(), seconds(90)),
		(Chupri, 90..114) => (AnimClip::flapping(), seconds(90)),
		_ => (AnimClip::still(), ((frame + 6) % FRAMES) as f32 / FRAMES as f32),
	}
}

fn capture(
	mut commands: Commands,
	review: Res<Review>,
	checks: Res<Preflight>,
	assets: Res<Assets<Mesh>>,
	server: Res<AssetServer>,
	time: Res<Time>,
	mut reel: ResMut<Reel>,
	subjects: Query<&Subject>,
	mut bodies: Query<(Entity, &MemberOf, &mut AnimRefRoot, &AnimMailbox)>,
	ready: Query<Has<KinAnimated>, (With<KinPreview>, With<Mesh3d>)>,
	pending: Query<(), Or<(With<PendingCharacterAssembly>, With<HiddenUntilSceneReady>)>>,
	mut settled: Local<u32>,
	mut waited: Local<u32>,
	mut exit: MessageWriter<AppExit>,
) {
	for mesh in &checks.0 {
		if matches!(server.load_state(mesh.id()), bevy::asset::LoadState::Failed(_)) {
			eprintln!("Failed to load {:?}", mesh.path());
			exit.write(AppExit::error());
			return;
		}
	}
	*waited += 1;
	if !pending.is_empty()
		|| (!review.stock && ready.iter().count() != review.species.len())
		|| (review.motion && !review.stock && ready.iter().any(|animated| !animated))
		|| (review.motion
			&& bodies.iter().filter(|(_, _, _, m)| m.posed).count() != review.species.len())
		|| checks.0.iter().any(|m| !assets.contains(m.id()))
	{
		if *waited > 1200 {
			eprintln!("Timed out waiting for Kin assets or fixed assemblies");
			exit.write(AppExit::error());
		}
		return;
	}
	if *settled < 12 {
		*settled += 1;
		return;
	}
	let started = *reel.started.get_or_insert_with(|| {
		println!("Kin ready: {} selected, {} verified", review.species.len(), checks.0.len());
		time.elapsed()
	});

	let frame = if review.frames.is_some() {
		if reel.requested == FRAMES {
			return;
		}
		reel.requested
	} else if review.output.is_some() {
		if reel.requested != 0 {
			return;
		}
		72
	} else {
		let elapsed = time.elapsed() - started;
		(elapsed.as_secs_f64() * FPS as f64) as u32 % FRAMES
	};
	if review.motion {
		let mut at_sample = true;
		for (entity, member, mut anim, mailbox) in &mut bodies {
			let Ok(subject) = subjects.get(member.0) else { continue };
			let (clip, progress) = sample(subject.0, frame);
			at_sample &=
				anim.0.clip == clip && mailbox.settled() && mailbox.clip_progress() == progress;
			anim.set_if_neq(AnimRefRoot(AnimRef::new(clip)));
			commands.entity(entity).insert(AnimProgress(progress));
		}
		// Let a single still finish its crossfade at the selected sample.
		if review.output.is_some() && !at_sample {
			return;
		}
	}
	let path = review
		.frames
		.as_ref()
		.map(|dir| dir.join(format!("{frame:04}.png")))
		.or_else(|| review.output.clone());
	if let Some(path) = path {
		reel.requested += 1;
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(path))
			.observe(shot_saved);
	}
}

// GPU readbacks may finish out of order. Wait for every screenshot before exiting.
fn shot_saved(
	_: On<ScreenshotCaptured>,
	review: Res<Review>,
	mut reel: ResMut<Reel>,
	mut exit: MessageWriter<AppExit>,
) {
	reel.saved += 1;
	let expected = if review.frames.is_some() { FRAMES } else { 1 };
	if reel.saved == expected {
		exit.write(AppExit::Success);
	}
}
