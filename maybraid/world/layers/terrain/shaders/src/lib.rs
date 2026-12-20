//! Terrain shaders: reusable Bevy materials and embedded WESL for Maybraid terrain work.

mod refraction_water;
mod terrain_shader;

pub use refraction_water::{RefractionWater, RefractionWaterPlugin};
pub use terrain_shader::{
	GroundCoverPlugin, TerrainBandUniform, TerrainGrassUniform, TerrainGroundUniform,
	TerrainNoiseUniform, TerrainShader, TerrainShaderPlugin, TerrainSwatchUniform,
	EVEN_BAND_BLEND_WEIGHT, EVEN_SWATCH_FOLD_WEIGHT,
};
