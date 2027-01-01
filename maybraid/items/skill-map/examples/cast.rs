//! Reproducible shots of the four spatial powers. Uses gameplay dispatch,
//! flight and collisions in a controlled outdoor scene, without the UI.
//! CAST_DIR selects a directory. CAST_FILM=1 records every frame.
//! CAST_POWER selects the first effect in the sequence. CAST_ONLY stops
//! after that cast. CAST_OVERHEAD shows the plan of the effect.
use avian3d::prelude::*;
use bevy::{
	prelude::*,
	render::view::screenshot::{save_to_disk, Capturing, Screenshot},
	time::TimeUpdateStrategy,
	window::WindowResolution,
};
use lod_avian::PhysicsInteractionLayer;
use maybraid_skill_map::{
	SkillEffectsPlugin, SkillKind, SkillMapEvent, SkillMapSystems, SkillMapUser,
};
use std::{f32::consts::TAU, path::PathBuf, time::Duration};
use threat_management_intelligence::ThreatTacticChanged;

const FPS: u32 = 24;
fn main() {
	let dir = PathBuf::from(std::env::var_os("CAST_DIR").unwrap_or_else(|| "captures".into()));
	std::fs::create_dir_all(&dir).unwrap();
	let width = std::env::var("CAST_WIDTH").ok().and_then(|s| s.parse().ok()).unwrap_or(1280);
	App::new()
		.add_plugins(
			DefaultPlugins
				.set(bevy::render::RenderPlugin {
					synchronous_pipeline_compilation: true,
					..default()
				})
				.set(WindowPlugin {
					primary_window: Some(Window {
						title: "Maybraid · The flooded court".into(),
						resolution: WindowResolution::new(width, width * 9 / 16)
							.with_scale_factor_override(1.),
						..default()
					}),
					..default()
				})
				.set(AssetPlugin {
					file_path: concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets").into(),
					..default()
				}),
		)
		.add_message::<ThreatTacticChanged>()
		.add_plugins(SkillEffectsPlugin)
		.insert_resource(bevy::light::DirectionalLightShadowMap { size: 1024 })
		.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_secs_f64(
			1. / FPS as f64,
		)))
		.insert_resource(ClearColor(Color::srgb(0.89, 0.49, 0.31)))
		.insert_resource(Film {
			dir,
			start: match std::env::var("CAST_POWER").as_deref() {
				Ok("Dumbwave") => 52,
				Ok("Rockadder") => 94,
				Ok("Cosimo") => 148,
				_ => 0,
			},
			overhead: std::env::var_os("CAST_OVERHEAD").is_some(),
			only: std::env::var_os("CAST_ONLY").is_some(),
			shoulder: std::env::var_os("CAST_SHOULDER").is_some(),
			all: std::env::var_os("CAST_FILM").is_some(),
		})
		.add_systems(Startup, setup)
		.add_systems(Update, shoot.before(SkillMapSystems::Dispatch))
		.add_systems(PostUpdate, hits.after(projectiles::ProjectileSystems::Sweep))
		.run();
}
#[derive(Resource)]
struct Film {
	dir: PathBuf,
	start: u32,
	overhead: bool,
	only: bool,
	shoulder: bool,
	all: bool,
}
fn hits(
	mut reader: MessageReader<projectiles::ProjectileContact>,
	heads: Query<(), With<projectiles::Flight>>,
) {
	for hit in reader.read() {
		if heads.contains(hit.projectile) {
			info!("Flight contact at {:?}", hit.point);
		}
	}
}
fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut paints: ResMut<Assets<StandardMaterial>>,
	server: Res<AssetServer>,
) {
	commands.spawn((
		Camera3d::default(),
		Msaa::Off,
		DistanceFog {
			color: Color::srgb(0.77, 0.49, 0.46),
			falloff: FogFalloff::Linear { start: 13., end: 80. },
			..default()
		},
	));
	commands.spawn((
		DirectionalLight { illuminance: 3100., shadow_maps_enabled: true, ..default() },
		Transform::from_xyz(-7., 9., -4.).looking_at(Vec3::ZERO, Vec3::Y),
	));
	// Vertex-coloured sky for a consistent dusk exposure at any camera pitch.
	let mut sky = Sphere::new(280.).mesh().uv(96, 80);
	if let Some(bevy::mesh::VertexAttributeValues::Float32x3(points)) =
		sky.attribute(Mesh::ATTRIBUTE_POSITION)
	{
		let palette = points
			.iter()
			.map(|p| {
				let t = (p[1] / 280.).max(0.);
				let dusk = Vec3::new(0.91, 0.315, 0.128)
					.lerp(Vec3::new(0.24, 0.083, 0.168), (t * 3.7).min(1.));
				let sky =
					dusk.lerp(Vec3::new(0.014, 0.017, 0.061), ((t - 0.23) * 2.1).clamp(0., 1.));
				sky.extend(1.).to_array()
			})
			.collect::<Vec<_>>();
		sky.insert_attribute(Mesh::ATTRIBUTE_COLOR, palette);
	}
	commands.spawn((
		Mesh3d(meshes.add(sky)),
		MeshMaterial3d(paints.add(StandardMaterial {
			unlit: true,
			cull_mode: None,
			fog_enabled: false,
			..default()
		})),
		bevy::light::NotShadowCaster,
	));
	let maps = commands.spawn_empty().id();
	commands
		.spawn((
			SkillMapUser::mapping(maps),
			Transform::from_xyz(0., 0.91, 0.),
			Visibility::default(),
			LinearVelocity::ZERO,
			GravityScale(1.25),
		))
		.with_child((
			Mesh3d(server.load("characters/kin/braidman-1.glb#Mesh0/Primitive0")),
			MeshMaterial3d(paints.add(StandardMaterial { unlit: true, ..default() })),
			Transform::from_xyz(0., -0.9, 0.)
				.with_scale(Vec3::splat(1.94))
				.with_rotation(Quat::from_rotation_y(std::f32::consts::PI)),
		));
	// A fixed basalt slab arrests the projectile.
	commands.spawn((
		RigidBody::Static,
		Collider::cuboid(3., 5., 3.),
		PhysicsInteractionLayer::fixed_layers(),
		Transform::from_xyz(0., 2., -17.),
	));
	let basalt = meshes.add(Cylinder::new(1., 1.).mesh().resolution(6));
	let disc = meshes.add(Cylinder::new(1., 1.).mesh().resolution(128));
	let spire = meshes.add(Cone::new(1., 1.).mesh().resolution(6));
	let gold = paints.add(Color::srgb(0.82, 0.51, 0.25));
	let sea = paints.add(Color::srgb(0.13, 0.31, 0.35));
	let rock = paints.add(Color::srgb(0.24, 0.28, 0.34));
	let slate = paints.add(Color::srgb(0.26, 0.35, 0.39));
	let green = paints.add(Color::srgb(0.09, 0.24, 0.24));
	let mut stone = |mesh: &Handle<Mesh>, paint: &Handle<StandardMaterial>, x, y, z, r, h| {
		commands.spawn((
			Mesh3d(mesh.clone()),
			MeshMaterial3d(paint.clone()),
			Transform::from_xyz(x, y, z).with_scale(Vec3::new(r, h, r)),
		));
	};
	stone(&disc, &sea, 0., -0.6, 0., 180., 0.7);
	for (i, r) in [13., 10.1, 10., 6.1, 6., 2.1, 2.].into_iter().enumerate() {
		stone(
			&disc,
			if i % 2 == 1 {
				&gold
			} else if i % 4 == 2 {
				&slate
			} else {
				&rock
			},
			0.,
			-0.25 + i as f32 * 0.01,
			0.,
			r,
			0.38,
		);
	}
	for i in 0..24 {
		let a = TAU * i as f32 / 24.;
		let x = 17. * a.sin();
		let z = -17. * a.cos();
		if i == 1 || i == 2 || i == 12 {
			continue;
		}
		let h = if i % 6 == 0 { 5. } else { 1.3 + 0.7 * (a * 8.).cos() };
		let r = if i % 6 == 0 { 1.7 } else { 0.64 };
		stone(&basalt, &rock, x, h * 0.5 - 0.5, z, r, h + 1.);
		stone(&basalt, &gold, x, h - 0.6, z, r * 1.015, 0.12);
		stone(&basalt, &slate, x, h, z, r * 1.08, 0.26);
	}
	for i in 0..140 {
		let a = i as f32 * 2.4;
		let r = 34. + (i * 19 % 44) as f32;
		let h = 4. + (i * 57 % 19) as f32;
		stone(&spire, &slate, r * a.cos(), -1., r * a.sin(), h * 1.35, h * 0.93);
		if i % 4 != 0 {
			for k in 0..4 {
				let t = k as f32;
				stone(
					&spire,
					&green,
					26. * a.cos(),
					(0.065 + 0.056 * t) * h,
					26. * a.sin(),
					(0.087 - 0.015 * t) * h,
					h * 0.19,
				);
			}
		}
	}
}
fn shoot(
	mut frame: Local<u32>,
	mut commands: Commands,
	mut camera: Single<&mut Transform, (With<Camera3d>, Without<SkillMapUser>)>,
	mut actor: Single<(Entity, &mut Transform, &LinearVelocity), With<SkillMapUser>>,
	mut events: MessageWriter<SkillMapEvent>,
	film: Res<Film>,
	capturing: Query<(), With<Capturing>>,
	mut exit: MessageWriter<AppExit>,
) {
	*frame += 1;
	let f = film.start + frame.saturating_sub(30);
	let (kind, i, len) = match f {
		0..=51 => (SkillKind::Fireball, f, 52),
		52..=93 => (SkillKind::Dumbwave, f - 52, 42),
		94..=147 => (SkillKind::Rockadder, f - 94, 54),
		148..=225 => (SkillKind::Cosimo, f - 148, 78),
		_ => {
			if f > 232 && capturing.is_empty() {
				exit.write(AppExit::Success);
			}
			return;
		}
	};
	if film.only && f - i != film.start {
		if i > 6 && capturing.is_empty() {
			exit.write(AppExit::Success);
		}
		return;
	}
	if *frame >= 30 && i == 2 {
		events.write(SkillMapEvent::Claim { user: actor.0, kind });
	}
	let t = i.saturating_sub(2) as f32 / FPS as f32;
	if kind == SkillKind::Cosimo && i > 2 {
		actor.1.translation.y = 0.91 + actor.2.y * t - 0.5 * 9.81 * 1.25 * t * t;
	}
	let (eye, target) = if film.overhead {
		let height = 18. + 37. * ((t - 0.17) / 0.54).clamp(0., 1.);
		(Vec3::new(0., height, height * 0.12), Vec3::ZERO)
	} else if film.shoulder {
		(
			Vec3::new(1.5, 3.3, 5.1),
			Vec3::new(0., if kind == SkillKind::Cosimo { 3. } else { 1.1 }, -3.5),
		)
	} else {
		match kind {
			SkillKind::Fireball => {
				let z = -(t * 27.).min(14.);
				(Vec3::new(8.15, 3.05, z + 4.55 + t * 1.75), Vec3::new(0., 1.82, z))
			}
			SkillKind::Dumbwave => {
				(Vec3::new(7. - t * 2., 8.8 + t, 15. + t * 1.6), Vec3::new(0., 1., 0.))
			}
			SkillKind::Rockadder => {
				// Keep the moving front in shot as the stacks rise.
				let pull = (t / 0.94).clamp(0., 1.);
				(
					Vec3::new(8. + pull * 9., 8. + pull * 11., 13. + pull * 13.),
					Vec3::new(0., 0.72, 0.),
				)
			}
			_ => {
				let h = actor.1.translation.y;
				let rise = (h * 0.53 - 3.8).max(0.);
				(
					Vec3::new(5. + t * 2.6, 3. + rise * 0.71, 16. + rise * 2.52),
					Vec3::new(0., 4.5 + rise, 0.),
				)
			}
		}
	};
	**camera = Transform::from_translation(eye).looking_at(target, Vec3::Y);
	if *frame >= 30 && (film.all || [5, 6, 8, 9, 12, 14, 17, 20, 25, 31, len - 5].contains(&i)) {
		commands
			.spawn(Screenshot::primary_window())
			.observe(save_to_disk(film.dir.join(format!("{kind:?}-{i:02}.png"))));
	}
}
