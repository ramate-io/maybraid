//! Terrain shaders: reusable Bevy materials and embedded WESL for Maybraid terrain work.

mod refraction_water;
mod terrain_shader;
mod water_disturbance;

pub use water_disturbance::{WaterDisturbanceGpu, WaterDisturbanceUniform, MAX_WATER_DISTURBANCES};

pub use refraction_water::{
	RefractionWater, RefractionWaterPlugin, ATTRIBUTE_WATER_BODY, ATTRIBUTE_WATER_FLOW,
	ATTRIBUTE_WATER_REST,
};
pub use terrain_shader::{
	GroundCoverPlugin, TerrainBandUniform, TerrainGrassUniform, TerrainGroundUniform,
	TerrainNoiseUniform, TerrainShader, TerrainShaderPlugin, TerrainSwatchUniform,
	EVEN_BAND_BLEND_WEIGHT, EVEN_SWATCH_FOLD_WEIGHT,
};
