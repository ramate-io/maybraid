//! Fixed-size upload shared by Durham contact history and the water fragment shader.

use bevy::{prelude::*, render::render_resource::ShaderType};

pub const MAX_WATER_DISTURBANCES: usize = 16;

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct WaterDisturbanceGpu {
	/// World X, resting Y, world Z, birth time.
	pub origin_birth: Vec4,
	/// Current drift XZ, actor heading XZ.
	pub motion: Vec4,
	/// Initial radius, strength, kind (step=0, impact=1, wake=2), lifetime.
	pub shape: Vec4,
	/// Occupancy lower-left XZ, texel spacing, exact 24-bit body identity (0 unknown).
	pub domain: Vec4,
	/// 16×16 conservative wet/visible texels, packed row-major into eight words.
	pub wet_bits: [UVec4; 2],
}

#[derive(Clone, Copy, Debug, Default, ShaderType)]
pub struct WaterDisturbanceUniform {
	pub events: [WaterDisturbanceGpu; MAX_WATER_DISTURBANCES],
	/// Number of active records, current time, reserved, reserved.
	pub meta: Vec4,
}
