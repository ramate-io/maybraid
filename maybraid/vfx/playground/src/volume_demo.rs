//! Synthetic sequence for checking depth and lifecycle; not production dust artwork.
use bevy::prelude::*;
use maybraid_vfx::{EffectLayer, EffectLayerGroup, EffectRecipe};

#[derive(Component, Clone, EffectRecipe)]
#[effect(name = "volume-demo", layers = Self::layers)]
pub(crate) struct VolumeDemo;
impl VolumeDemo {
	/// A scene-space depth reference, owned by this preview so reset/cancel remove it.
	pub(crate) fn add_occluder(
		added: On<Add<VolumeDemo>>,
		mut commands: Commands,
		mut meshes: ResMut<Assets<Mesh>>,
		mut materials: ResMut<Assets<StandardMaterial>>,
	) {
		commands.spawn((
			ChildOf(added.entity),
			Name::new("volume-demo-occluder"),
			Mesh3d(meshes.add(Cuboid::new(0.3, 2.5, 0.3))),
			MeshMaterial3d(
				materials.add(StandardMaterial {
					base_color: Color::srgb(0.15, 0.35, 0.65),
					..default()
				}),
			),
			Transform::from_xyz(0.1, 0.05, 0.0),
		));
	}

	pub fn layers(&self) -> EffectLayerGroup {
		EffectLayer::volume_flipbook_path("vfx/fixtures/volume_puffs/puffs.volume_flipbook.json")
			.with_name("animated density")
			.into_group()
	}
}
