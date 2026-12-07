//! Opaque toon shading and rest-coordinate dissolution, independent of mesh motion.
//!
//! Adapted from the mesh-clip surface in PR #1663. Recipes own the style and
//! animation envelope; the material owns only the current appearance.
//! This material renders mesh geometry. Flipbook cards and density volumes use
//! their existing materials; neither routes through this procedural coverage field.

use bevy::{
	asset::embedded_asset, prelude::*, render::render_resource::AsBindGroup, shader::ShaderRef,
};

/// Resource-free appearance. Colors are converted to linear RGB at realization.
/// Lighting is an artistic world-space direction, not a scene light or shadow.
#[derive(Clone, Debug)]
pub struct ToonDissolve {
	pub light_direction: Vec3,
	pub thresholds: Vec2,
	/// Dark, middle, and bright bands. Alpha is ignored: retained fragments are opaque.
	pub colors: [Color; 3],
}

impl Default for ToonDissolve {
	fn default() -> Self {
		Self {
			light_direction: Vec3::new(-3.8, 5.5, 3.0),
			thresholds: Vec2::new(0.04, 0.62),
			colors: [
				Color::linear_rgb(0.34, 0.19, 0.085),
				Color::linear_rgb(0.58, 0.37, 0.17),
				Color::linear_rgb(0.84, 0.59, 0.31),
			],
		}
	}
}

/// Normalized lifetime interval over which a surface disappears. Separate from style
/// so the same material can be driven by procedural motion, a clip, or manual controls.
#[derive(Clone, Copy, Debug)]
pub struct DissolveEnvelope {
	pub start: f32,
	pub end: f32,
}

impl Default for DissolveEnvelope {
	fn default() -> Self {
		Self { start: 0.55, end: 1.0 }
	}
}

impl DissolveEnvelope {
	/// Fully retained before `start`, fully discarded at `end`. Reversed/zero-width
	/// intervals become a step at `start`; invalid timing disappears safely.
	pub fn cutoff(self, age: f32, duration: f32) -> f32 {
		if !age.is_finite()
			|| !duration.is_finite()
			|| duration <= 0.0
			|| !self.start.is_finite()
			|| !self.end.is_finite()
		{
			return 1.02;
		}
		let t = (age / duration).clamp(0.0, 1.0);
		let start = self.start.clamp(0.0, 1.0);
		let end = self.end.clamp(start, 1.0);
		let progress = if end > start {
			((t - start) / (end - start)).clamp(0.0, 1.0)
		} else if t < start {
			0.0
		} else {
			1.0
		};
		-0.02 + progress * 1.04
	}
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ToonDissolveMaterial {
	/// Threshold into the seeded mesh-rest field, not a flipbook frame or opacity.
	#[uniform(0)]
	cutoff: Vec4,
	/// Fixed per body; moving the mesh or advancing its clock does not resample noise.
	#[uniform(1)]
	seed: UVec4,
	#[uniform(2)]
	light: Vec4,
	#[uniform(3)]
	dark: Vec4,
	#[uniform(4)]
	mid: Vec4,
	#[uniform(5)]
	bright: Vec4,
	#[uniform(6)]
	thresholds: Vec4,
}

impl ToonDissolveMaterial {
	pub fn new(style: &ToonDissolve, seed: u32) -> Self {
		Self::from_spawn(style, seed, &crate::VfxSpawn::default())
	}

	pub fn from_spawn(style: &ToonDissolve, seed: u32, spawn: &crate::VfxSpawn) -> Self {
		let tint = spawn.tint_or_white().to_linear();
		let gain = Vec3::new(tint.red, tint.green, tint.blue) * spawn.clamped_intensity();
		let color = |c: Color| {
			let c = c.to_linear();
			(Vec3::new(c.red, c.green, c.blue) * gain).extend(1.0)
		};
		let direction = style
			.light_direction
			.try_normalize()
			.filter(|v| v.is_finite())
			.unwrap_or(Vec3::Y);
		let thresholds = if style.thresholds.is_finite() {
			Vec2::new(
				style.thresholds.x.min(style.thresholds.y),
				style.thresholds.x.max(style.thresholds.y),
			)
			.clamp(Vec2::splat(-1.0), Vec2::ONE)
		} else {
			Vec2::new(0.04, 0.62)
		};
		Self {
			cutoff: Vec4::splat(-0.02),
			seed: UVec4::new(seed, 0, 0, 0),
			light: direction.extend(0.0),
			dark: color(style.colors[0]),
			mid: color(style.colors[1]),
			bright: color(style.colors[2]),
			thresholds: thresholds.extend(0.0).extend(0.0),
		}
	}

	pub fn set_cutoff(&mut self, cutoff: f32) {
		self.cutoff.x = if cutoff.is_finite() { cutoff.clamp(-0.02, 1.02) } else { 1.02 };
	}

	pub fn cutoff(&self) -> f32 {
		self.cutoff.x
	}
}

impl Material for ToonDissolveMaterial {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/parts/toon_dissolve/surface.wesl").into()
	}
	fn fragment_shader() -> ShaderRef {
		Self::vertex_shader()
	}
	// Mask enables MAY_DISCARD in the depth-writing phase. Opaque would omit the
	// depth-only fragment shader and leave invisible fragments in the depth buffer.
	fn alpha_mode(&self) -> AlphaMode {
		AlphaMode::Mask(0.5)
	}
	fn prepass_vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/parts/toon_dissolve/prepass.wesl").into()
	}
	fn prepass_fragment_shader() -> ShaderRef {
		Self::prepass_vertex_shader()
	}
	fn enable_prepass() -> bool {
		true
	}
	fn enable_shadows() -> bool {
		false
	}
}

pub struct ToonDissolvePlugin;
impl Plugin for ToonDissolvePlugin {
	fn build(&self, app: &mut App) {
		embedded_asset!(app, "toon_dissolve/surface.wesl");
		bevy::shader::load_shader_library!(app, "toon_dissolve/common.wesl");
		embedded_asset!(app, "toon_dissolve/prepass.wesl");
		if !app.is_plugin_added::<MaterialPlugin<ToonDissolveMaterial>>() {
			app.add_plugins(MaterialPlugin::<ToonDissolveMaterial>::default());
		}
	}
}

#[cfg(test)]
mod tests;
