//! `cargo run -p vfx-playground --example landing_motion -- show landing-motion --seed 13`
use bevy::prelude::*;
use maybraid_vfx::{EffectLayerGroup, EffectRecipe, LandingLobes, LandingMotion};
use vfx_playground::{
	PendingStartupCommand, PlaygroundCommand, VfxPlaygroundPlugin, VfxPreviewAppExt,
};

#[derive(Component, Clone, EffectRecipe)]
#[effect(name = "landing-motion", layers = Self::layers)]
struct LandingPreview(LandingLobes);
impl LandingPreview {
	fn layers(&self) -> EffectLayerGroup {
		self.0.layers()
	}
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let startup = PlaygroundCommand::parse_startup_command()?;
	App::new()
		.add_plugins(DefaultPlugins.set(AssetPlugin {
			file_path: format!("{}/../../assets", env!("CARGO_MANIFEST_DIR")),
			..default()
		}))
		.add_plugins(VfxPlaygroundPlugin)
		.register_vfx_preview("landing-motion", || LandingPreview(LandingLobes::default()))
		.register_vfx_preview("landing-directed", || {
			LandingPreview(LandingLobes {
				motion: LandingMotion {
					count: 24,
					radius: 1.3,
					strength: 1.4,
					direction: Vec3::new(0.5, 0.1, 0.0),
					duration: 1.6,
					..default()
				},
				..default()
			})
		})
		.insert_resource(PendingStartupCommand(startup))
		.run();
	Ok(())
}
