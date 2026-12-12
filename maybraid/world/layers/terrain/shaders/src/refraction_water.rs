//! Refraction water material (ported from naturescapes).

use bevy::{
	asset::embedded_asset,
	mesh::{MeshVertexAttribute, MeshVertexBufferLayoutRef},
	pbr::{MaterialPipeline, MaterialPipelineKey},
	prelude::*,
	reflect::TypePath,
	render::render_resource::{
		AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError, VertexFormat,
	},
	shader::{load_shader_library, ShaderRef},
};

/// Cached visual channels, 40 bytes/vertex in addition to the shared lattice.
pub const ATTRIBUTE_WATER_REST: MeshVertexAttribute =
	MeshVertexAttribute::new("WaterRest", 0x57415400, VertexFormat::Float32x4);
pub const ATTRIBUTE_WATER_FLOW: MeshVertexAttribute =
	MeshVertexAttribute::new("WaterFlow", 0x57415401, VertexFormat::Float32x4);
pub const ATTRIBUTE_WATER_BODY: MeshVertexAttribute =
	MeshVertexAttribute::new("WaterBody", 0x57415402, VertexFormat::Float32);
/// Actual shared-lattice XZ pitch; controls the resolvable geometric wave bands.
pub const ATTRIBUTE_WATER_PITCH: MeshVertexAttribute =
	MeshVertexAttribute::new("WaterPitch", 0x57415403, VertexFormat::Float32);

/// Registers the embedded WESL and [`MaterialPlugin`] for [`RefractionWater`].
pub struct RefractionWaterPlugin;

impl Plugin for RefractionWaterPlugin {
	fn build(&self, app: &mut App) {
		embedded_asset!(app, "refraction_water.wesl");
		// Imported shader modules need a permanent asset handle; embedding bytes
		// alone does not populate Bevy's runtime shader-module registry.
		load_shader_library!(app, "water_disturbance.wesl");
		app.add_plugins(MaterialPlugin::<RefractionWater>::default());
	}
}

/// Rolling water with depth absorption, sky reflection and normal-driven foam.
#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct RefractionWater {
	/// Multiplier for the shallow/deep scattering colors (white is neutral).
	/// Alpha scales optical absorption.
	#[uniform(0)]
	pub water_color: LinearRgba,
	/// Shallow water tint (beach / clear water).
	#[uniform(0)]
	pub shallow_color: LinearRgba,
	/// Deep water tint (ocean / lake depths).
	#[uniform(0)]
	pub deep_color: LinearRgba,
	/// `x` = distortion strength, `y` = depth scale, `z` = close-fade strength.
	#[uniform(0)]
	pub params: Vec4,
	/// World XZ foam-pattern axis, near-bank foam boost, overall foam strength.
	/// Foam activity comes from fragment-normal steepness, independent of wave height.
	#[uniform(0)]
	pub foam: Vec4,
	/// View: 0 beauty, 1 displacement, 2 normals, 3 foam, 4 flow.
	/// Y: time override (-1 live), Z: flow multiplier, W: geometry multiplier.
	#[uniform(0)]
	pub debug: Vec4,
	/// Up to four programmable swells, depth shoaling and a separate visual current.
	/// The shader saturates the summed amplitude plus maximum shoal gain to 1.95 m,
	/// within the 2 m culling bounds; nominal amplitudes have no hidden wind scale.
	#[uniform(0)]
	pub motion: crate::WaterMotionUniform,
	#[uniform(8)]
	pub disturbances: crate::WaterDisturbanceUniform,
}

impl Default for RefractionWater {
	fn default() -> Self {
		Self {
			water_color: LinearRgba::new(1.0, 1.0, 1.0, 0.99),
			shallow_color: LinearRgba::new(0.035, 0.42, 0.36, 1.0),
			deep_color: LinearRgba::new(0.008, 0.055, 0.13, 1.0),
			params: Vec4::new(0.006, 30.0, 1.0, 0.0),
			foam: Vec4::new(-0.35, 1.0, 0.55, 0.28),
			debug: Vec4::new(0.0, -1.0, 1.0, 1.0),
			motion: default(),
			disturbances: default(),
		}
	}
}

impl RefractionWater {
	/// Replace the programmable swell set; empty disables wave displacement.
	pub fn set_swells(
		&mut self,
		swells: &[crate::WaterSwell],
	) -> Result<(), crate::WaterMotionError> {
		self.motion.set_swells(swells)
	}

	pub fn swells(&self) -> Vec<crate::WaterSwell> {
		self.motion.swells()
	}

	pub fn set_shoaling(
		&mut self,
		shoaling: crate::WaterShoaling,
	) -> Result<(), crate::WaterMotionError> {
		self.motion.set_shoaling(shoaling)
	}

	/// Visual current: blend 0 inherits cached flow, 1 overrides it. Lines are
	/// independent of foam steepness and this does not change gameplay currents.
	pub fn set_current(
		&mut self,
		velocity: Vec2,
		blend: f32,
		line_strength: f32,
	) -> Result<(), crate::WaterMotionError> {
		self.motion.set_current(velocity, blend, line_strength)
	}

	pub fn set_current_line_strength(
		&mut self,
		strength: f32,
	) -> Result<(), crate::WaterMotionError> {
		self.motion.set_current_line_strength(strength)
	}

	pub fn current_line_strength(&self) -> f32 {
		self.motion.current.w
	}

	#[inline]
	pub fn distortion_strength(&self) -> f32 {
		self.params.x
	}

	#[inline]
	pub fn depth_scale(&self) -> f32 {
		self.params.y
	}

	#[inline]
	pub fn close_fade_strength(&self) -> f32 {
		self.params.z
	}
}

impl Material for RefractionWater {
	fn vertex_shader() -> ShaderRef {
		Self::fragment_shader()
	}

	fn specialize(
		_pipeline: &MaterialPipeline,
		descriptor: &mut RenderPipelineDescriptor,
		layout: &MeshVertexBufferLayoutRef,
		_key: MaterialPipelineKey<Self>,
	) -> Result<(), SpecializedMeshPipelineError> {
		descriptor.vertex.buffers = vec![layout.0.get_layout(&[
			Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
			ATTRIBUTE_WATER_REST.at_shader_location(3),
			ATTRIBUTE_WATER_FLOW.at_shader_location(4),
			ATTRIBUTE_WATER_BODY.at_shader_location(5),
			ATTRIBUTE_WATER_PITCH.at_shader_location(6),
		])?];
		Ok(())
	}

	fn fragment_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/", "refraction_water.wesl").into()
	}

	fn reads_view_transmission_texture(&self) -> bool {
		true
	}

	fn enable_prepass() -> bool {
		false
	}

	fn enable_shadows() -> bool {
		false
	}

	fn alpha_mode(&self) -> AlphaMode {
		AlphaMode::Opaque
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::asset::AssetPlugin;
	use bevy::pbr::Material;
	use bevy::prelude::App;
	use bevy::shader::ShaderRef;
	use bevy::MinimalPlugins;

	#[test]
	fn default_material_uniforms() {
		let m = RefractionWater::default();
		assert!((m.water_color.alpha - 0.99).abs() < 1e-5);
		assert!((m.distortion_strength() - 0.006).abs() < 1e-6);
		assert!((m.depth_scale() - 30.0).abs() < 1e-5);
		assert!((m.close_fade_strength() - 1.0).abs() < 1e-5);
	}

	#[test]
	fn material_alpha_mode_is_opaque() {
		assert_eq!(RefractionWater::default().alpha_mode(), AlphaMode::Opaque);
	}

	#[test]
	fn fragment_shader_ref_matches_embedded_asset_path() {
		let expected =
			concat!("embedded://", env!("CARGO_CRATE_NAME"), "/", "refraction_water.wesl");
		match <RefractionWater as Material>::fragment_shader() {
			ShaderRef::Path(p) => assert_eq!(p.to_string(), expected),
			_ => assert!(false, "expected embedded shader path"),
		}
	}

	#[test]
	fn embedded_wesl_registers_with_asset_plugin() {
		let mut app = App::new();
		app.add_plugins(MinimalPlugins);
		app.add_plugins(AssetPlugin::default());
		embedded_asset!(app, "refraction_water.wesl");
		embedded_asset!(app, "water_disturbance.wesl");
		app.update();
	}
	#[test]
	fn disturbance_library_is_requested_by_material_plugin() {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, AssetPlugin::default()));
		app.init_asset::<Shader>().init_asset_loader::<bevy::shader::ShaderLoader>();
		app.add_plugins(RefractionWaterPlugin);
		// An embedded byte source alone does not create an asset-server handle.
		// This protects the import registration that the runtime pipeline needs.
		let path = concat!("embedded://", env!("CARGO_CRATE_NAME"), "/water_disturbance.wesl");
		assert!(app.world().resource::<AssetServer>().get_handle::<Shader>(path).is_some());
	}
}
