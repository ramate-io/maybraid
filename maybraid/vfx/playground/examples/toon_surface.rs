//! Shared static mesh appearance; no production artwork or animation preset.
use bevy::{
	core_pipeline::prepass::{DepthPrepass, NormalPrepass},
	prelude::*,
};
use maybraid_vfx::{EffectDefinition, EffectLayer, MeshPart, VfxPlugin, VfxSpawn};

fn main() {
	App::new()
		.add_plugins(DefaultPlugins.set(AssetPlugin {
			file_path: format!("{}/../../assets", env!("CARGO_MANIFEST_DIR")),
			..default()
		}))
		.add_plugins(VfxPlugin)
		.insert_resource(ClearColor(Color::srgb(0.08, 0.09, 0.11)))
		.add_systems(Startup, setup)
		.run();
}

fn setup(
	mut commands: Commands,
	mut meshes: ResMut<Assets<Mesh>>,
	mut materials: ResMut<Assets<StandardMaterial>>,
) {
	commands.spawn((
		Camera3d::default(),
		DepthPrepass,
		NormalPrepass,
		Transform::from_xyz(3.0, 2.5, 7.0).looking_at(Vec3::Y * 0.5, Vec3::Y),
	));
	let mesh = meshes.add(Sphere::new(0.6).mesh().uv(24, 16));
	let backdrop = meshes.add(Cuboid::new(1.4, 1.4, 0.15));
	let blue = materials.add(StandardMaterial {
		base_color: Color::srgb(0.1, 0.35, 0.8),
		unlit: true,
		..default()
	});
	for (index, dissolve) in [0.0, 0.5, 1.0].into_iter().enumerate() {
		let x = (index as f32 - 1.0) * 2.0;
		let definition = EffectDefinition::new(
			"surface fixture",
			[EffectLayer::mesh(MeshPart::new(mesh.clone(), 600.0).with_dissolve(dissolve))
				.with_transform(
					Transform::from_scale(Vec3::new(0.9, 1.2, 0.8))
						.with_rotation(Quat::from_rotation_y(0.4)),
				)],
		);
		let root = maybraid_vfx::spawn_vfx(
			&mut commands,
			&definition,
			VfxSpawn { seed: Some(7), ..default() },
		);
		commands.entity(root).insert(Transform::from_xyz(x, 0.5, 0.0));
		commands.spawn((
			Mesh3d(backdrop.clone()),
			MeshMaterial3d(blue.clone()),
			Transform::from_xyz(x, 0.5, -0.5),
		));
	}
}
