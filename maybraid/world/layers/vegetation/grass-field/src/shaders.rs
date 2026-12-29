//! Grass compute / draw entry points. They import `vegetation_shaders::wesl::*`.

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::shader::load_shader_library;

pub const POPULATE_SHADER: &str =
	concat!("embedded://", env!("CARGO_CRATE_NAME"), "/shaders/populate.wesl");
pub const SELECT_SHADER: &str =
	concat!("embedded://", env!("CARGO_CRATE_NAME"), "/shaders/select.wesl");
pub const FINALIZE_SHADER: &str =
	concat!("embedded://", env!("CARGO_CRATE_NAME"), "/shaders/finalize.wesl");
pub const BLADE_SHADER: &str =
	concat!("embedded://", env!("CARGO_CRATE_NAME"), "/shaders/blade.wesl");

pub struct GrassShadersPlugin;

impl Plugin for GrassShadersPlugin {
	fn build(&self, app: &mut App) {
		if !app.is_plugin_added::<terrain_shaders::GroundCoverPlugin>() {
			app.add_plugins(terrain_shaders::GroundCoverPlugin);
		}
		load_shader_library!(app, "shaders/stand.wesl");
		load_shader_library!(app, "shaders/cover.wesl");
		embedded_asset!(app, "shaders/populate.wesl");
		embedded_asset!(app, "shaders/select.wesl");
		embedded_asset!(app, "shaders/finalize.wesl");
		embedded_asset!(app, "shaders/blade.wesl");
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn shader_refs_match_embedded_layout() -> anyhow::Result<()> {
		assert_eq!(SELECT_SHADER, "embedded://vegetation_grass_field/shaders/select.wesl");
		assert_eq!(BLADE_SHADER, "embedded://vegetation_grass_field/shaders/blade.wesl");
		Ok(())
	}

	#[test]
	fn embedded_entry_points_register() {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.add_plugins(AssetPlugin::default());
		app.init_asset::<bevy::shader::Shader>();
		app.add_plugins(GrassShadersPlugin);
		app.update();
	}

	#[test]
	fn card_root_corners_survive_deformation() -> anyhow::Result<()> {
		let card = crate::BladeTemplate::for_lod(crate::GeometryLod::Card);
		let roots: Vec<_> = card.vertices.iter().filter(|v| v.t == 0.0).map(|v| v.side).collect();
		assert_eq!(roots, [-1.0, 1.0]);

		// Both shared deformation functions pin t=0 to the same point.
		// A single-segment tapered card has no other source of width.
		let shader = include_str!("shaders/blade.wesl");
		let (_, body) = shader
			.split_once("fn deform_surface(")
			.ok_or_else(|| anyhow::anyhow!("missing deformation"))?;
		let (base, _) = body
			.split_once("deform_along_curve(")
			.ok_or_else(|| anyhow::anyhow!("missing wind"))?;
		assert!(base.contains("if (t == 0.0) { return surface.position; }"));
		Ok(())
	}

	#[test]
	fn entry_points_import_wesl_library() -> anyhow::Result<()> {
		let select = include_str!("shaders/select.wesl");
		let blade = include_str!("shaders/blade.wesl");
		let finalize = include_str!("shaders/finalize.wesl");
		assert!(select.contains("import vegetation_shaders::wesl::lod"));
		assert!(select.contains("import vegetation_shaders::wesl::layout"));
		assert!(select.contains("import vegetation_shaders::wesl::parting"));
		assert!(blade.contains("import vegetation_grass_field::shaders::cover"));
		assert!(
			include_str!("shaders/cover.wesl").contains("import vegetation_shaders::wesl::curve")
		);
		assert!(blade.contains("import vegetation_shaders::wesl::wind"));
		assert!(blade.contains("import vegetation_shaders::wesl::shading"));
		assert!(blade.contains("import vegetation_shaders::wesl::parting"));
		assert!(blade.contains("import vegetation_shaders::wesl::shadows"));
		assert!(!blade.contains("fn vertex(template:"), "WESL reserves `template` as a keyword");
		assert!(finalize.contains("DrawIndexedIndirect"));
		Ok(())
	}
}
