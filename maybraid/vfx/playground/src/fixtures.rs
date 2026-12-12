//! Small representation comparisons available through the normal `show` command.
use bevy::prelude::*;
use maybraid_vfx::{
	EffectDefinition, EffectLayer, EffectRecipe, LayerMotion, LayerVariation, MeshPart, MeshRef,
	ScalarCurve, VolumeFlipbookPart,
};

use crate::VfxPreviewAppExt;

pub(crate) struct PlaygroundFixtures;
impl PlaygroundFixtures {
	pub fn register(app: &mut App) {
		// Fixture geometry is shared across shows. Production recipes reference assets.
		let mesh: MeshRef = app
			.world_mut()
			.resource_mut::<Assets<Mesh>>()
			.add(Sphere::new(0.6).mesh().uv(24, 16))
			.into();
		let motion_mesh = mesh.clone();
		let volume_mesh = mesh.clone();
		app.register_vfx_preview("motion-mesh", move || MotionFixture {
			mesh: motion_mesh.clone(),
			volume: false,
		})
		.register_vfx_preview("motion-volume", move || MotionFixture {
			mesh: volume_mesh.clone(),
			volume: true,
		})
		.register_vfx_preview("toon-surface", move || ToonSurface { mesh: mesh.clone() })
		.add_observer(ToonSurface::add_backdrops);
	}
}

#[derive(Component, Clone)]
struct MotionFixture {
	mesh: MeshRef,
	volume: bool,
}
impl EffectRecipe for MotionFixture {
	fn effect_definition(&self) -> EffectDefinition {
		let layer = if self.volume {
			EffectLayer::volume_flipbook(
				VolumeFlipbookPart::new("vfx/fixtures/volume_puffs/puffs.volume_flipbook.json")
					.with_opacity_curve(ScalarCurve::smooth(1.0, 0.0).during(0.6, 1.0)),
			)
		} else {
			EffectLayer::mesh(
				MeshPart::new(self.mesh.clone(), 1.4)
					.with_dissolve_curve(ScalarCurve::smooth(0.0, 1.0).during(0.6, 1.0)),
			)
		};
		EffectDefinition::new(
			"layer-motion",
			layer
				.into_group()
				.repeated(5)
				.staggered(0.06)
				.radial(0.4)
				.varied(LayerVariation {
					translation: Vec3::splat(0.04),
					yaw: 0.2,
					scale: 0.1,
					delay: 0.02,
				})
				.with_motion(LayerMotion {
					displacement: Vec3::X,
					travel: ScalarCurve::ease_out(0.0, 1.0),
					scale: ScalarCurve::smooth(0.15, 0.5).during(0.0, 0.35),
					yaw: ScalarCurve::linear(0.0, 0.4),
					..default()
				}),
		)
	}
}

/// Three fixed coverage levels make holes and fully removed geometry easy to compare.
#[derive(Component, Clone)]
struct ToonSurface {
	mesh: MeshRef,
}
impl EffectRecipe for ToonSurface {
	fn effect_definition(&self) -> EffectDefinition {
		EffectDefinition::new(
			"toon-surface",
			[0.0, 0.5, 1.0].into_iter().enumerate().map(|(index, dissolve)| {
				EffectLayer::mesh(MeshPart::new(self.mesh.clone(), 600.0).with_dissolve(dissolve))
					.with_name(format!("dissolve {dissolve:.1}"))
					.with_transform(
						Transform::from_xyz((index as f32 - 1.0) * 2.0, 0.0, 0.0)
							.with_scale(Vec3::new(0.9, 1.2, 0.8))
							.with_rotation(Quat::from_rotation_y(0.4)),
					)
			}),
		)
	}
}
impl ToonSurface {
	fn add_backdrops(
		added: On<Add<ToonSurface>>,
		mut commands: Commands,
		mut meshes: ResMut<Assets<Mesh>>,
		mut materials: ResMut<Assets<StandardMaterial>>,
	) {
		let mesh = meshes.add(Cuboid::new(1.4, 1.4, 0.15));
		let material = materials.add(StandardMaterial {
			base_color: Color::srgb(0.1, 0.35, 0.8),
			unlit: true,
			..default()
		});
		// Root ownership keeps backdrop placement, repeated shows, reset and cancellation
		// consistent with the effect. These are scene props, not additional VFX layers.
		for index in 0..3 {
			commands.spawn((
				ChildOf(added.entity),
				Name::new("toon-surface-backdrop"),
				Mesh3d(mesh.clone()),
				MeshMaterial3d(material.clone()),
				Transform::from_xyz((index as f32 - 1.0) * 2.0, 0.0, -0.5),
			));
		}
	}
}

#[cfg(test)]
mod tests;
