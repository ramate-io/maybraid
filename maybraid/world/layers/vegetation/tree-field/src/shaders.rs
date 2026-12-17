//! Tree compute / draw entry points. They import `vegetation_shaders::wesl::*`.

use bevy::asset::embedded_asset;
use bevy::prelude::*;
use bevy::shader::load_shader_library;

pub const SELECT_WOOD_SHADER: &str =
	concat!("embedded://", env!("CARGO_CRATE_NAME"), "/shaders/select_wood.wesl");
pub const SELECT_FOLIAGE_SHADER: &str =
	concat!("embedded://", env!("CARGO_CRATE_NAME"), "/shaders/select_foliage.wesl");
pub const FINALIZE_SHADER: &str =
	concat!("embedded://", env!("CARGO_CRATE_NAME"), "/shaders/finalize.wesl");
pub const WOOD_SHADER: &str =
	concat!("embedded://", env!("CARGO_CRATE_NAME"), "/shaders/wood.wesl");
pub const FOLIAGE_SHADER: &str =
	concat!("embedded://", env!("CARGO_CRATE_NAME"), "/shaders/foliage.wesl");

pub struct TreeShadersPlugin;

impl Plugin for TreeShadersPlugin {
	fn build(&self, app: &mut App) {
		load_shader_library!(app, "shaders/layout.wesl");
		load_shader_library!(app, "shaders/shadows.wesl");
		load_shader_library!(app, "shaders/lighting.wesl");
		load_shader_library!(app, "shaders/authored.wesl");
		load_shader_library!(app, "shaders/authored_lod.wesl");
		load_shader_library!(app, "shaders/palm.wesl");
		load_shader_library!(app, "shaders/hanging.wesl");
		load_shader_library!(app, "shaders/foliage_kits.wesl");
		embedded_asset!(app, "shaders/select_wood.wesl");
		embedded_asset!(app, "shaders/select_foliage.wesl");
		embedded_asset!(app, "shaders/finalize.wesl");
		embedded_asset!(app, "shaders/wood.wesl");
		embedded_asset!(app, "shaders/foliage.wesl");
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn shader_refs_match_embedded_layout() -> anyhow::Result<()> {
		assert_eq!(SELECT_WOOD_SHADER, "embedded://vegetation_tree_field/shaders/select_wood.wesl");
		assert_eq!(WOOD_SHADER, "embedded://vegetation_tree_field/shaders/wood.wesl");
		assert_eq!(FOLIAGE_SHADER, "embedded://vegetation_tree_field/shaders/foliage.wesl");
		Ok(())
	}

	#[test]
	fn entry_points_import_wesl_library() -> anyhow::Result<()> {
		let wood = include_str!("shaders/wood.wesl");
		let foliage = include_str!("shaders/foliage.wesl");
		let select_wood = include_str!("shaders/select_wood.wesl");
		let select_foliage = include_str!("shaders/select_foliage.wesl");
		assert!(wood.contains("import vegetation_shaders::wesl::curve"));
		assert!(wood.contains("import vegetation_shaders::wesl::wind"));
		assert!(wood.contains("import vegetation_shaders::wesl::shading"));
		assert!(foliage.contains("import vegetation_shaders::wesl::curve"));
		assert!(foliage.contains("leaf_surface_vertex"));
		assert!(foliage.contains("canopy_clump_albedo"));
		assert!(foliage.contains("crown_layer_albedo"));
		assert!(foliage.contains("grass_variation_palette"));
		assert!(foliage.contains("leaf_cluster_keep_for_style"));
		assert!(foliage.contains("drape_strand_mask"));
		assert!(foliage.contains("import vegetation_shaders::wesl::shading"));
		assert!(select_wood.contains("import vegetation_shaders::wesl::lod"));
		assert!(select_foliage.contains("import vegetation_shaders::wesl::lod"));
		assert!(!wood.contains("fn vertex(template:"), "WESL reserves `template` as a keyword");
		Ok(())
	}
}
