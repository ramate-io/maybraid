//! Smooth world-space controls for broad relief and independently busy local terrain.

use bevy_math::Vec2;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainCharacter {
	pub relief: f32,
	pub roughness: f32,
	pub stamp_density: f32,
	pub stamp_strength: f32,
	pub prevailing_axis: Vec2,
}

/// Inputs are part of mesh identity, never dependent on a streaming cell or LOD.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TerrainCharacterField {
	pub seed: u32,
	pub regional_size: f32,
	pub relief: f32,
	pub roughness: f32,
	pub stamp_density: f32,
	pub stamp_strength: f32,
	pub enabled: bool,
}

impl TerrainCharacterField {
	pub fn new(seed: u32) -> Self {
		Self {
			seed,
			regional_size: 40_960.0,
			relief: 1.0,
			roughness: 1.0,
			stamp_density: 1.0,
			stamp_strength: 1.0,
			enabled: true,
		}
	}

	pub fn size(&self) -> f32 {
		self.regional_size.clamp(20_480.0, 81_920.0)
	}

	pub fn origin_at(&self, p: Vec2) -> Vec2 {
		(p / self.size()).floor() * self.size()
	}

	/// The landmarks remain well within the allocation, including their falloff.
	pub fn plain_center(&self, origin: Vec2) -> Vec2 {
		origin + (Vec2::new(0.66, 0.30) + self.landmark_offset(origin, 31)) * self.size()
	}

	pub fn plateau_center(&self, origin: Vec2) -> Vec2 {
		origin + (Vec2::new(0.68, 0.72) + self.landmark_offset(origin, 53)) * self.size()
	}

	pub fn enclave_center(&self, origin: Vec2) -> Vec2 {
		self.plain_center(origin) + Vec2::new(-0.035, 0.015) * self.size()
	}

	pub fn sample(&self, p: Vec2) -> TerrainCharacter {
		if !self.enabled {
			return TerrainCharacter {
				relief: 1.0,
				roughness: 1.0,
				stamp_density: 1.0,
				stamp_strength: 1.0,
				prevailing_axis: Vec2::X,
			};
		}
		let origin = self.origin_at(p);
		let size = self.size();
		let plain =
			self.ellipse_weight(p, self.plain_center(origin), Vec2::new(0.23, 0.17) * size, 81);
		let plateau =
			self.ellipse_weight(p, self.plateau_center(origin), Vec2::new(0.21, 0.16) * size, 83);
		let enclave =
			self.ellipse_weight(p, self.enclave_center(origin), Vec2::splat(0.045 * size), 87);
		let quiet = plain.max(plateau) * (1.0 - enclave);
		// Separate salts and wavelengths: relief is not a proxy for roughness or occupancy.
		let relief = 0.35 + 0.9 * self.value(p, size * 0.19, 1);
		let roughness = 0.2 + 1.1 * self.value(p, size * 0.065, 2);
		let density = 0.5 + 0.5 * self.value(p, size * 0.11, 3);
		let strength = 0.55 + 0.45 * self.value(p, size * 0.08, 4);
		let angle = (self.value(p, size * 0.35, 5) - 0.5) * 1.3;
		TerrainCharacter {
			relief: self.relief.max(0.0) * relief * (1.0 - 0.90 * quiet),
			roughness: self.roughness.max(0.0)
				* (roughness * (1.0 - 0.86 * quiet) + 0.55 * enclave),
			stamp_density: self.stamp_density.max(0.0)
				* (density * (1.0 - 0.86 * quiet) + 0.4 * enclave),
			stamp_strength: self.stamp_strength.max(0.0)
				* (strength * (1.0 - 0.92 * quiet) + 0.4 * enclave),
			prevailing_axis: Vec2::new(angle.cos(), angle.sin()),
		}
	}

	fn landmark_offset(&self, origin: Vec2, salt: u32) -> Vec2 {
		let p = origin + Vec2::splat(self.size() * 0.5);
		Vec2::new(
			self.value(p, self.size() * 0.73, salt),
			self.value(p, self.size() * 0.61, salt + 1),
		) * 0.07 - Vec2::splat(0.035)
	}

	fn ellipse_weight(&self, p: Vec2, center: Vec2, radii: Vec2, salt: u32) -> f32 {
		// Broad bounded irregularity keeps quiet zones from reading as geometric cutouts.
		let warp = (self.value(p, self.size() * 0.07, salt) - 0.5) * 0.4;
		let d = ((p - center) / radii).length() + warp;
		let t = ((1.0 - d) / 0.55).clamp(0.0, 1.0);
		t * t * t * (10.0 + t * (-15.0 + 6.0 * t))
	}

	fn value(&self, p: Vec2, spacing: f32, salt: u32) -> f32 {
		let q = p / spacing;
		let i = q.floor();
		let t = q - i;
		let t = t * t * (Vec2::splat(3.0) - 2.0 * t);
		let corner = |dx: i32, dz: i32| {
			let mut h = self.seed
				^ salt.wrapping_mul(0x9e37_79b9)
				^ (i.x as i32).wrapping_add(dx).cast_unsigned().wrapping_mul(73_856_093)
				^ (i.y as i32).wrapping_add(dz).cast_unsigned().wrapping_mul(19_349_663);
			h = (h ^ (h >> 16)).wrapping_mul(0x85eb_ca6b);
			h = (h ^ (h >> 13)).wrapping_mul(0xc2b2_ae35);
			(h >> 8) as f32 / 16_777_215.0
		};
		let a = corner(0, 0) + (corner(1, 0) - corner(0, 0)) * t.x;
		let b = corner(0, 1) + (corner(1, 1) - corner(0, 1)) * t.x;
		a + (b - a) * t.y
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn independent_controls_and_rough_enclave() {
		let field = TerrainCharacterField::new(42);
		let origin = Vec2::ZERO;
		let rough = field.sample(field.enclave_center(origin));
		let quiet = field.sample(field.plain_center(origin) + Vec2::new(3000.0, 0.0));
		assert!(rough.roughness > quiet.roughness * 3.0);
		assert!(rough.stamp_strength > quiet.stamp_strength * 3.0);
		let changed =
			TerrainCharacterField { relief: 2.0, ..field }.sample(Vec2::new(-930.0, 280.0));
		let original = field.sample(Vec2::new(-930.0, 280.0));
		assert_eq!(changed.relief, original.relief * 2.0);
		assert_eq!(changed.roughness, original.roughness);
		assert_eq!(changed.stamp_density, original.stamp_density);
	}

	#[test]
	fn continuous_across_negative_allocation_boundaries() {
		let field = TerrainCharacterField::new(71);
		for boundary in [-field.size(), 0.0, field.size()] {
			let a = field.sample(Vec2::new(boundary - 0.1, 18000.0));
			let b = field.sample(Vec2::new(boundary + 0.1, 18000.0));
			assert!((a.relief - b.relief).abs() < 0.001);
			assert!((a.roughness - b.roughness).abs() < 0.001);
			assert!(a.prevailing_axis.is_finite());
		}
	}
}
