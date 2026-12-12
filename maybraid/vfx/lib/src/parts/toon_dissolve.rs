//! Shared opaque mesh shading and normalized coverage. Recipes own artistic settings.

use bevy::{
	asset::embedded_asset,
	prelude::*,
	render::render_resource::{AsBindGroup, ShaderType},
	shader::ShaderRef,
};

/// One layer of the supported seeded value-noise mask. Weights are normalized together.
#[derive(Clone, Copy, Debug)]
pub struct NoiseOctave {
	pub frequency: f32,
	pub weight: f32,
	pub offset: Vec3,
}

impl Default for NoiseOctave {
	fn default() -> Self {
		Self { frequency: 1.0, weight: 1.0, offset: Vec3::ZERO }
	}
}

/// Explicit mapping from mesh-local rest coordinates into the mask's coordinate system.
/// For a mesh authored in centimetres, for example, use a scale of 0.01 to author
/// frequencies per metre. This transform never changes the mesh's placement.
#[derive(Clone, Debug)]
pub struct DissolveNoise {
	pub mask_from_mesh: Transform,
	pub octaves: [NoiseOctave; 2],
	/// Authored salt combined with the resolved instance seed.
	pub seed: u32,
}

impl Default for DissolveNoise {
	fn default() -> Self {
		Self {
			mask_from_mesh: Transform::IDENTITY,
			octaves: [NoiseOctave::default(), NoiseOctave { weight: 0.0, ..default() }],
			seed: 0,
		}
	}
}

impl DissolveNoise {
	fn weights(&self) -> Vec2 {
		let weights =
			self.octaves.map(|o| if o.weight.is_finite() { o.weight.max(0.0) } else { 0.0 });
		let maximum = weights[0].max(weights[1]);
		if maximum == 0.0 {
			return Vec2::X;
		}
		let scaled = Vec2::from_array(weights) / maximum;
		scaled / (scaled.x + scaled.y)
	}
}

/// Neutral three-band appearance, configured entirely in Rust.
/// The direction is artistic world-space lighting, not a Bevy scene light.
#[derive(Clone, Debug)]
pub struct ToonDissolve {
	pub light_direction: Vec3,
	pub thresholds: Vec2,
	/// Dark, middle, and bright bands. Retained fragments are opaque; alpha is ignored.
	pub colors: [Color; 3],
	pub noise: DissolveNoise,
}

impl Default for ToonDissolve {
	fn default() -> Self {
		Self {
			light_direction: Vec3::Y,
			thresholds: Vec2::new(0.0, 0.5),
			colors: [
				Color::linear_rgb(0.25, 0.25, 0.25),
				Color::linear_rgb(0.5, 0.5, 0.5),
				Color::linear_rgb(0.75, 0.75, 0.75),
			],
			noise: DissolveNoise::default(),
		}
	}
}

/// Scalar authored/runtime control, separate from appearance and clock ownership.
/// Zero retains the entire mesh, one discards it; intermediate values threshold
/// its fixed seeded field. Generic composition can supply any normalized envelope.
#[derive(Component, Clone, Copy, Debug, Default)]
pub struct MeshDissolve(pub f32);

impl MeshDissolve {
	pub fn normalized(self) -> f32 {
		if self.0.is_finite() {
			self.0.clamp(0.0, 1.0)
		} else {
			1.0
		}
	}
}

// One uniform binding avoids a separate GPU binding for every artistic control.
#[derive(Clone, Debug, ShaderType)]
struct SurfaceUniform {
	dissolve: Vec4,
	seed: UVec4,
	light: Vec4,
	dark: Vec4,
	mid: Vec4,
	bright: Vec4,
	thresholds: Vec4,
	mask_from_mesh: Mat4,
	/// frequency0, frequency1, normalized weight0, normalized weight1.
	noise: Vec4,
	offset0: Vec4,
	offset1: Vec4,
	deformation: Vec4,
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct ToonDissolveMaterial {
	#[uniform(0)]
	surface: SurfaceUniform,
}

impl ToonDissolveMaterial {
	pub fn new(style: &ToonDissolve, seed: u32) -> Self {
		Self::from_spawn(style, seed, &crate::VfxSpawn::default())
	}

	pub fn from_spawn(style: &ToonDissolve, seed: u32, spawn: &crate::VfxSpawn) -> Self {
		let tint = spawn.tint_or_white().to_linear();
		let gain = Vec3::new(tint.red, tint.green, tint.blue) * spawn.clamped_intensity();
		let color = |color: Color| {
			let c = color.to_linear();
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
			Self::default_thresholds()
		};
		let frequencies = style.noise.octaves.map(|o| {
			if o.frequency.is_finite() {
				o.frequency.max(0.0)
			} else {
				1.0
			}
		});
		let offsets = style.noise.octaves.map(|o| {
			if o.offset.is_finite() {
				o.offset.extend(0.0)
			} else {
				Vec4::ZERO
			}
		});
		let weights = style.noise.weights();
		let mapping = style.noise.mask_from_mesh.to_matrix();
		Self {
			surface: SurfaceUniform {
				dissolve: Vec4::ZERO,
				seed: UVec4::new(seed ^ style.noise.seed, 0, 0, 0),
				light: direction.extend(0.0),
				dark: color(style.colors[0]),
				mid: color(style.colors[1]),
				bright: color(style.colors[2]),
				thresholds: thresholds.extend(0.0).extend(0.0),
				mask_from_mesh: if mapping.is_finite() { mapping } else { Mat4::IDENTITY },
				noise: Vec4::new(frequencies[0], frequencies[1], weights.x, weights.y),
				offset0: offsets[0],
				offset1: offsets[1],
				deformation: Vec4::ZERO,
			},
		}
	}

	fn default_thresholds() -> Vec2 {
		Vec2::new(0.0, 0.5)
	}

	pub fn set_dissolve(&mut self, value: f32) {
		self.surface.dissolve.x = MeshDissolve(value).normalized();
	}

	pub fn dissolve(&self) -> f32 {
		self.surface.dissolve.x
	}
}

impl Material for ToonDissolveMaterial {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/parts/toon_dissolve/surface.wesl").into()
	}
	fn fragment_shader() -> ShaderRef {
		Self::vertex_shader()
	}
	// Mask enables the depth-only fragment shader so dissolved holes do not occlude.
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

pub(crate) fn sync_deformation(
	layers: Query<(
		&crate::motion::VfxLayerMotion,
		&crate::spawn::VfxLayerLife,
		&MeshMaterial3d<ToonDissolveMaterial>,
	)>,
	mut materials: ResMut<Assets<ToonDissolveMaterial>>,
) {
	for (motion, life, material) in &layers {
		let Some(sample) = motion.motion.pose.as_ref().and_then(|pose| pose.deformation.as_ref())
		else {
			continue;
		};
		let value = sample(crate::ScalarCurve::normalized_age(life.age, life.duration));
		if materials.get(&material.0).is_some_and(|m| m.surface.deformation != value) {
			if let Some(mut material) = materials.get_mut(&material.0) {
				material.surface.deformation = value;
			}
		}
	}
}
