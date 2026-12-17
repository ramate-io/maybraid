//! Grass species recipes. Appearance stays here; deformation math stays in WESL.

use bevy::math::Vec3;
use vegetation_shaders::wesl::VegetationPalette;

/// Moderate-height field species. Heights sit between POM turf (~9.5 cm) and
/// authored tuft patches (~1.15 m).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrassSpecies {
	pub height_m: f32,
	pub width_m: f32,
	pub bend: f32,
	/// Negative exponents select a pinnate frond. The magnitude controls taper.
	pub taper: f32,
	pub stiffness: f32,
	pub height_jitter: f32,
	pub palette: VegetationPalette,
}

impl GrassSpecies {
	/// Lush painterly meadow blade, BotW-like: ~58 cm, arched rest pose, soft taper.
	pub fn meadow() -> Self {
		Self {
			height_m: 0.58,
			width_m: 0.078,
			bend: 0.78,
			taper: 0.72,
			stiffness: 0.05,
			height_jitter: 0.22,
			palette: VegetationPalette::botw_meadow(),
		}
	}

	/// Slightly taller, cooler shade grass for slopes.
	pub fn shade() -> Self {
		Self {
			height_m: 0.70,
			width_m: 0.068,
			bend: 0.92,
			taper: 0.78,
			stiffness: 0.08,
			height_jitter: 0.26,
			palette: VegetationPalette {
				root_rgb: Vec3::new(0.04, 0.18, 0.07),
				tip_rgb: Vec3::new(0.28, 0.54, 0.16),
			},
		}
	}

	/// Warm straw and olive, flexible arid grass.
	pub fn dry() -> Self {
		Self {
			width_m: 0.055,
			bend: 1.05,
			stiffness: 0.12,
			palette: VegetationPalette {
				root_rgb: Vec3::new(0.14, 0.16, 0.035),
				tip_rgb: Vec3::new(0.62, 0.48, 0.16),
			},
			..Self::meadow()
		}
	}

	pub fn marsh() -> Self {
		Self {
			height_m: 1.0,
			width_m: 0.06,
			bend: 0.42,
			stiffness: 0.25,
			palette: VegetationPalette {
				root_rgb: Vec3::new(0.025, 0.12, 0.08),
				tip_rgb: Vec3::new(0.22, 0.47, 0.32),
			},
			..Self::meadow()
		}
	}

	pub fn alpine() -> Self {
		Self {
			height_m: 0.32,
			width_m: 0.065,
			bend: 0.55,
			stiffness: 0.18,
			palette: VegetationPalette {
				root_rgb: Vec3::new(0.035, 0.12, 0.12),
				tip_rgb: Vec3::new(0.28, 0.49, 0.43),
			},
			..Self::meadow()
		}
	}

	/// Arching fronds with a continuous rachis and paired, staggered pinnae.
	pub fn fern() -> Self {
		Self {
			width_m: 0.26,
			bend: 0.92,
			taper: -0.55,
			palette: VegetationPalette {
				root_rgb: Vec3::new(0.016, 0.13, 0.094),
				tip_rgb: Vec3::new(0.32, 0.72, 0.24),
			},
			..Self::tropical()
		}
	}

	pub fn tropical() -> Self {
		Self {
			height_m: 1.15,
			width_m: 0.11,
			bend: 0.95,
			stiffness: 0.06,
			palette: VegetationPalette {
				root_rgb: Vec3::new(0.025, 0.13, 0.035),
				tip_rgb: Vec3::new(0.39, 0.62, 0.11),
			},
			..Self::meadow()
		}
	}

	pub fn with_coverage_height(mut self, height_m: f32) -> Self {
		self.height_m = height_m.max(0.05);
		self
	}
}

impl Default for GrassSpecies {
	fn default() -> Self {
		Self::meadow()
	}
}
