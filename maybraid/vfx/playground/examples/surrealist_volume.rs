//! Density-only review: cargo run -p vfx-playground --example surrealist_volume -- show surrealist-volume
use bevy::prelude::*;
use maybraid_vfx::{EffectLayer, EffectLayerGroup, EffectRecipe};
use vfx_playground::{
	PendingStartupCommand, PlaygroundCommand, VfxPlaygroundPlugin, VfxPreviewAppExt,
};

#[derive(Component, Clone, EffectRecipe)]
#[effect(name = "surrealist-volume", layers = Self::layers)]
struct SurrealistVolume;

impl SurrealistVolume {
	fn layers(&self) -> EffectLayerGroup {
		EffectLayer::volume_flipbook_path("vfx/surrealist_dust/surrealist.volume_flipbook.json")
			.with_name("reference density only")
			.into_group()
	}
}

fn main() -> Result<(), Box<dyn std::error::Error>> {
	let startup = PlaygroundCommand::parse_startup_command()?;
	App::new()
		.add_plugins(DefaultPlugins.set(AssetPlugin {
			file_path: format!("{}/../../assets", env!("CARGO_MANIFEST_DIR")),
			..default()
		}))
		.insert_resource(PendingStartupCommand(startup))
		.add_plugins(VfxPlaygroundPlugin)
		.register_vfx_preview("surrealist-volume", || SurrealistVolume)
		.run();
	Ok(())
}
