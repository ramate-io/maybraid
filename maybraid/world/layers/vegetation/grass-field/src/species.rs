//! Grass species recipes. Appearance stays here; deformation math stays in WESL.

use bevy::math::Vec3;
use vegetation_shaders::wesl::VegetationPalette;

/// GPU construction recipe, packed privately into the existing taper channel.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum GrassForm {
	#[default]
	Meadow,
	Spear,
	Reed,
	Flowers,
	Fern,
}

impl GrassForm {
	fn pack(self, taper: f32) -> f32 {
		let taper = taper.abs().clamp(0.15, 3.9);
		match self {
			Self::Meadow => taper,
			Self::Spear => 4.0 + taper,
			Self::Reed => 8.0 + taper,
			Self::Flowers => 12.0 + taper,
			Self::Fern => -taper,
		}
	}
}

/// Parameters for one GPU construction. Grove sites supply their authored height.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GrassSpecies {
	pub form: GrassForm,
	pub height_m: f32,
	pub width_m: f32,
	pub bend: f32,
	/// Positive blade width taper exponent; construction recipe is selected by `form`.
	pub taper: f32,
	pub stiffness: f32,
	pub height_jitter: f32,
	pub palette: VegetationPalette,
}

impl GrassSpecies {
	/// Lush painterly meadow blade, BotW-like: ~58 cm, arched rest pose, soft taper.
	pub fn meadow() -> Self {
		Self {
			form: GrassForm::Meadow,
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
			form: GrassForm::Meadow,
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

	/// Broad elephant-grass spears with a stiff sheath and arching fountain crown.
	pub fn monster() -> Self {
		Self {
			height_m: 1.8,
			width_m: 0.22,
			bend: 0.78,
			form: GrassForm::Spear,
			taper: 0.65,
			stiffness: 0.12,
			..Self::tropical()
		}
	}

	/// GPU-composed stalk, two alternating leaves and a warm seed plume.
	pub fn reed() -> Self {
		Self {
			height_m: 1.5,
			width_m: 0.075,
			bend: 0.12,
			form: GrassForm::Reed,
			taper: 0.6,
			stiffness: 0.24,
			..Self::marsh()
		}
	}

	/// Meadow with occasional paired flower stalks and shallow petal cups.
	pub fn flowers() -> Self {
		Self { form: GrassForm::Flowers, ..Self::meadow() }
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
			form: GrassForm::Fern,
			taper: 0.55,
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

	pub(crate) fn packed_form_taper(self) -> f32 {
		self.form.pack(self.taper)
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

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{GrassField, GrassFieldSettings, GrassPatch};
	#[test]
	fn constructive_recipes_keep_single_site_upload_and_unmixed_palette() {
		let recipes = [
			GrassSpecies::meadow(),
			GrassSpecies::monster(),
			GrassSpecies::reed(),
			GrassSpecies::flowers(),
			GrassSpecies::fern(),
		];
		for (index, species) in recipes.into_iter().enumerate() {
			let patch = GrassPatch::from_height_sites(17, [(Vec3::ZERO, 1.3)])
				.with_species(species)
				.with_gpu_tufts();
			let field = GrassField::rebuild([&patch], &GrassFieldSettings::default());
			assert_eq!(field.blades.len(), 1, "GPU parts must not become CPU blades");
			let blade = field.blades[0];
			assert_eq!(blade.palette.truncate(), species.palette.tip_rgb);
			let kind = if blade.shape.y < 0.0 { 4 } else { (blade.shape.y / 4.0).floor() as usize };
			assert_eq!(kind, index);
			assert_eq!(blade.height_m, 1.3);
			assert!(species.taper > 0.0);
		}
	}
}
