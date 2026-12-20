//! Importable WESL vegetation library plus CPU mirrors of the same contracts.
//!
//! Entry-point shaders (grass, bush, and tree wood/foliage) should
//! `import vegetation_shaders::wesl::…` rather than copy these functions.
//! Recipes and species appearance stay outside this math layer.
//!
//! ## Import-and-call example
//!
//! ```wesl
//! import vegetation_shaders::wesl::hash::{hash_u32, density_rank, plant_id};
//! import vegetation_shaders::wesl::curve::{
//!     blade_rest_sample, ribbon_vertex, stable_frame, attachment_frame,
//!     branch_rest_sample, branch_radius_at, woody_surface_vertex,
//! };
//! import vegetation_shaders::wesl::wind::{wind_field, deform_along_curve};
//! import vegetation_shaders::wesl::lod::{projected_height_px, lod_bucket, nested_keep};
//! import vegetation_shaders::wesl::shading::{grass_albedo, grass_variation_palette, painterly_lit};
//! import vegetation_shaders::wesl::layout::{BladeDescriptor, GrassViewUniform, GrassPartingUniform};
//! import vegetation_shaders::wesl::parting::{part_along_curve, part_along_length, depth_gap_weight};
//! ```
//!
//! [`import_smoke.wesl`](wesl/import_smoke.wesl) compiles this pattern.
//!
//! ## Bush / tree follow-up ([#1638](https://github.com/ramate-io/maybraid/issues/1638), trees)
//!
//! Reuse `curve` (including `stable_frame` / `attachment_frame` / `branch_rest_sample`
//! / woody and teardrop leaf surfaces), `wind` (higher `stiffness` for wood),
//! `shading` (`wood_albedo`, `leaf_painterly_lit`, `crown_albedo`, `crown_layer_albedo`,
//! `canopy_clump_albedo`, `leaf_cluster_mask`, `canopy_interior_shade`), `lod`
//! (`tree_default` farther than bush), `hash`, and
//! `layout`. Keep wood/foliage entry points distinct from grass. Extra branch/leaf
//! GPU structs and species recipes stay in the bush or tree crate.

use bevy::prelude::*;
use bevy::shader::{load_shader_library, Shader};

pub mod canopy;
pub mod curve;
pub mod hash;
pub mod layout;
pub mod lod;
pub mod parting;
pub mod shading;
pub mod tuft;
pub mod wind;

pub use canopy::{CanopyFieldParams, CanopyFieldSample};
pub use curve::{
	attachment_frame, blade_rest_sample, blade_width_at, branch_radius_at, branch_rest_sample,
	leaf_surface_normal, leaf_surface_vertex, leaf_teardrop_width, ribbon_normal, ribbon_vertex,
	stable_frame, woody_surface_normal, woody_surface_vertex, CurveSample, LocalFrame,
};
pub use hash::{
	density_rank, hash_lattice, hash_u32, hash_u32_to_unit, plant_id, value_noise_2, VegetationHash,
};
pub use layout::{
	BladeDescriptor, DrawIndexedIndirect, GeometryLod, GrassDrawParams, GrassPartingUniform,
	GrassPatchHeader, GrassViewUniform, BLADE_DESCRIPTOR_STRIDE, DRAW_INDEXED_INDIRECT_STRIDE,
	GRASS_LOD_CARD, GRASS_LOD_COUNT, GRASS_LOD_MID, GRASS_LOD_NEAR, GRASS_VIEW_KIND_CAMERA,
	GRASS_VIEW_KIND_SHADOW, MAX_PARTING_OCCLUDERS, PATCH_HEADER_STRIDE,
};
pub use lod::{
	lod_bucket, lod_fade, nested_keep, projected_height_px, LodDecision, LodThresholds,
	ProjectedSize,
};
pub use parting::{
	capsule_away_xz, capsule_behind_weight, capsule_lateral_xz, capsule_radial_weight, clip_to_uv,
	depth_gap_weight, ground_occluder_weight, max_parting_displacement_m, part_along_curve,
	part_along_length, parting_along, raster_disc_away, raster_disc_weight, reconstruct_world,
	screen_part_direction, stronger_part_xz, world_part_from_screen, PartingCapsule,
	PartingEnvelope, PARTING_MODE_DEPTH, PARTING_MODE_OFF, PARTING_MODE_RASTER, PARTING_MODE_WORLD,
};
pub use shading::{
	canopy_clump_albedo, canopy_interior_shade, crown_albedo, crown_layer_albedo,
	drape_strand_mask, drape_strand_tint, grass_albedo, grass_variation_palette,
	leaf_close_uses_cluster, leaf_cluster_alpha_for_style, leaf_cluster_keep,
	leaf_cluster_keep_for_style, leaf_cluster_mask, leaf_cluster_outward_normal, leaf_cluster_tint,
	leaf_painterly_lit, meadow_color_field, painterly_lit, two_sided_wrap, wood_albedo,
	LeafCluster, VegetationPalette, LEAF_CLOSE_CRISP, LEAF_CLOSE_DITHER, LEAF_CLOSE_SMOOTH,
};
pub use tuft::{tuft_vertex, tuft_vertex_count, TuftVertex};
pub use wind::{
	deform_along_curve, max_wind_displacement_m, wind_field, WindDeform, WindField, WindInputs,
};

/// Asset path for the import-smoke WESL (library composition check).
pub const IMPORT_SMOKE_SHADER: &str =
	concat!("embedded://", env!("CARGO_CRATE_NAME"), "/wesl/import_smoke.wesl");

/// Registers reusable vegetation WESL modules as embedded shader assets.
pub struct VegetationWeslPlugin;

impl Plugin for VegetationWeslPlugin {
	fn build(&self, app: &mut App) {
		// Headless HCSG / presentation tests add AssetPlugin without RenderPlugin.
		// Playgrounds already have Shader via DefaultPlugins; re-init races Handles.
		if app.world().get_resource::<Assets<Shader>>().is_none() {
			app.init_asset::<Shader>();
		}
		world_surface::register(app);
		load_shader_library!(app, "wesl/hash.wesl");
		load_shader_library!(app, "wesl/ecology.wesl");
		load_shader_library!(app, "wesl/bark.wesl");
		load_shader_library!(app, "wesl/canopy.wesl");
		load_shader_library!(app, "wesl/tuft.wesl");
		load_shader_library!(app, "wesl/foliage_mask.wesl");
		load_shader_library!(app, "wesl/curve.wesl");
		load_shader_library!(app, "wesl/junction.wesl");
		load_shader_library!(app, "wesl/stand.wesl");
		load_shader_library!(app, "wesl/wind.wesl");
		load_shader_library!(app, "wesl/lod.wesl");
		load_shader_library!(app, "wesl/grove.wesl");
		load_shader_library!(app, "wesl/shading.wesl");
		load_shader_library!(app, "wesl/shadows.wesl");
		load_shader_library!(app, "wesl/layout.wesl");
		load_shader_library!(app, "wesl/parting.wesl");
		load_shader_library!(app, "wesl/import_smoke.wesl");
	}
}

impl VegetationWeslPlugin {
	/// Import path Bevy assigns to `embedded://vegetation_shaders/wesl/<stem>.wesl`.
	pub fn import_path(stem: &str) -> String {
		format!("vegetation_shaders::wesl::{stem}")
	}
}

#[cfg(test)]
mod tests {
	use bevy::prelude::*;
	use bevy::shader::Shader;

	use super::*;

	#[test]
	fn import_paths_match_embedded_wesl_layout() -> anyhow::Result<()> {
		assert_eq!(VegetationWeslPlugin::import_path("hash"), "vegetation_shaders::wesl::hash");
		assert_eq!(VegetationWeslPlugin::import_path("curve"), "vegetation_shaders::wesl::curve");
		assert_eq!(
			VegetationWeslPlugin::import_path("parting"),
			"vegetation_shaders::wesl::parting"
		);
		assert_eq!(IMPORT_SMOKE_SHADER, "embedded://vegetation_shaders/wesl/import_smoke.wesl");
		Ok(())
	}

	#[test]
	fn embedded_wesl_library_registers_with_asset_plugin() {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.add_plugins(AssetPlugin::default());
		app.add_plugins(VegetationWeslPlugin);
		app.update();
		assert!(app.world().get_resource::<Assets<Shader>>().is_some());
	}

	#[test]
	fn does_not_reinitialize_shader_assets_after_render_like_hosts() {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.add_plugins(AssetPlugin::default());
		app.init_asset::<Shader>();
		app.add_plugins(VegetationWeslPlugin);
		app.update();
		assert!(app.world().get_resource::<Assets<Shader>>().is_some());
	}

	#[test]
	fn import_smoke_source_imports_each_library_module() -> anyhow::Result<()> {
		let smoke = include_str!("wesl/import_smoke.wesl");
		for stem in [
			"hash", "ecology", "curve", "wind", "lod", "grove", "shading", "layout", "parting",
			"bark", "junction", "stand",
		] {
			assert!(
				smoke.contains(&format!("import vegetation_shaders::wesl::{stem}")),
				"import_smoke.wesl must import {stem}"
			);
		}
		let _modules = [
			include_str!("wesl/hash.wesl"),
			include_str!("wesl/ecology.wesl"),
			include_str!("wesl/bark.wesl"),
			include_str!("wesl/junction.wesl"),
			include_str!("wesl/stand.wesl"),
			include_str!("wesl/curve.wesl"),
			include_str!("wesl/wind.wesl"),
			include_str!("wesl/lod.wesl"),
			include_str!("wesl/grove.wesl"),
			include_str!("wesl/shading.wesl"),
			include_str!("wesl/layout.wesl"),
			include_str!("wesl/parting.wesl"),
		];
		Ok(())
	}
}
