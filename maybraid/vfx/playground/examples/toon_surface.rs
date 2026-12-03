//! Isolated surface review: retained, partially dissolved, and discarded meshes.
//! `cargo run -p vfx-playground --example toon_surface`
use bevy::{
	core_pipeline::prepass::{DepthPrepass, NormalPrepass},
	prelude::*,
};
use maybraid_vfx::{ToonDissolve, ToonDissolveMaterial, ToonDissolvePlugin};

fn main() {
	App::new()
		.add_plugins(DefaultPlugins.set(AssetPlugin {
			file_path: format!("{}/../../assets", env!("CARGO_MANIFEST_DIR")),
			..default()
		}))
		.add_plugins(ToonDissolvePlugin)
		.insert_resource(ClearColor(Color::srgb(0.08, 0.09, 0.11)))
		.add_systems(Startup, setup)
		.run();
}

fn setup(
	mut commands: Commands,
	assets: Res<AssetServer>,
	mut meshes: ResMut<Assets<Mesh>>,
	mut surfaces: ResMut<Assets<ToonDissolveMaterial>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
) {
	commands.spawn((
		Camera3d::default(),
		DepthPrepass,
		NormalPrepass,
		Transform::from_xyz(3.0, 2.5, 7.0).looking_at(Vec3::new(0.0, 0.5, 0.0), Vec3::Y),
	));
	let mesh = assets.load("vfx/dust/bodies/Shoulder.glb#Mesh0/Primitive0");
	let backdrop = meshes.add(Cuboid::new(1.4, 1.4, 0.15));
	let blue = materials.add(StandardMaterial {
		base_color: Color::srgb(0.1, 0.35, 0.8),
		unlit: true,
		..default()
	});
	for (index, cutoff) in [-0.02, 0.5, 1.02].into_iter().enumerate() {
		let x = (index as f32 - 1.0) * 2.0;
		let mut surface = ToonDissolveMaterial::new(&ToonDissolve::default(), 13);
		surface.set_cutoff(cutoff);
		commands.spawn((
			Mesh3d(mesh.clone()),
			MeshMaterial3d(surfaces.add(surface)),
			Transform::from_xyz(x, 0.5, 0.0)
				.with_rotation(Quat::from_rotation_y(0.4))
				.with_scale(Vec3::new(0.9, 1.2, 0.8)),
		));
		commands.spawn((
			Mesh3d(backdrop.clone()),
			MeshMaterial3d(blue.clone()),
			Transform::from_xyz(x, 0.5, -0.5),
		));
	}
}
