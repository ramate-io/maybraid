//! Same composition and normalized motion on an ordinary mesh and an animated volume.
//! Run with `show motion-mesh --seed 13` or `show motion-volume --seed 13`.
use bevy::prelude::*;
use maybraid_vfx::{
	EffectDefinition, EffectLayer, EffectRecipe, LayerMotion, LayerVariation, MeshPart, MeshRef,
	ScalarCurve, VolumeFlipbookPart,
};
use vfx_playground::{
	PendingStartupCommand, PlaygroundCommand, VfxPlaygroundPlugin, VfxPreviewAppExt,
};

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
					displacement: Vec3::X * 1.0,
					travel: ScalarCurve::ease_out(0.0, 1.0),
					scale: ScalarCurve::smooth(0.15, 0.5).during(0.0, 0.35),
					yaw: ScalarCurve::linear(0.0, 0.4),
				}),
		)
	}
}
fn main() -> Result<(), Box<dyn std::error::Error>> {
	let startup = PlaygroundCommand::parse_startup_command().map_err(std::io::Error::other)?;
	let mut app = App::new();
	app.add_plugins(DefaultPlugins.set(AssetPlugin {
		file_path: format!("{}/../../assets", env!("CARGO_MANIFEST_DIR")),
		..default()
	}))
	.add_plugins(VfxPlaygroundPlugin)
	.insert_resource(PendingStartupCommand(startup));
	// Only the test fixture creates geometry. Production recipes use MeshRef paths.
	let mesh: MeshRef = app
		.world_mut()
		.resource_mut::<Assets<Mesh>>()
		.add(Sphere::new(0.5).mesh().uv(16, 12))
		.into();
	let volume_mesh = mesh.clone();
	app.register_vfx_preview("motion-mesh", move || MotionFixture {
		mesh: mesh.clone(),
		volume: false,
	})
	.register_vfx_preview("motion-volume", move || MotionFixture {
		mesh: volume_mesh.clone(),
		volume: true,
	})
	.run();
	Ok(())
}
