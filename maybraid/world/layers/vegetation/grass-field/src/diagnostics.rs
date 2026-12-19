//! Optional field counters. Off unless `MAYBRAID_GRASS_DIAGNOSTICS` is set.

use bevy::prelude::*;

use crate::select::CompactedLists;

/// Last-frame CPU-side submission stats (GPU counters are not read back).
#[derive(Resource, Clone, Debug, Default)]
pub struct GrassFieldStats {
	pub blades_resident: u32,
	pub patches_resident: u32,
	pub considered: u32,
	pub submitted: u32,
	pub overflow: u32,
	pub triangles: u32,
	pub instances_near: u32,
	pub instances_mid: u32,
	pub instances_card: u32,
	pub generation: u64,
}

impl GrassFieldStats {
	pub fn from_lists(
		blades_resident: u32,
		patches_resident: u32,
		generation: u64,
		lists: &CompactedLists,
	) -> Self {
		Self {
			blades_resident,
			patches_resident,
			considered: lists.considered,
			submitted: lists.submitted,
			overflow: lists.overflow.iter().copied().sum(),
			triangles: lists.triangle_count(),
			instances_near: lists.instance_count(0),
			instances_mid: lists.instance_count(1),
			instances_card: lists.instance_count(2),
			generation,
		}
	}
}

/// Independent camera and caster ablations. Both keep descriptors and
/// compute selection active. Camera masks leave all light views alone.
#[derive(Default)]
pub struct GroveDrawMask {
	pub wood: bool,
	pub foliage: bool,
	pub grass: bool,
	pub body: bool,
	pub fringe: bool,
	pub coverage: bool,
	pub lighting: bool,
}

impl GroveDrawMask {
	pub fn camera() -> &'static Self {
		static MASK: std::sync::LazyLock<GroveDrawMask> = std::sync::LazyLock::new(|| {
			GroveDrawMask::parse(&std::env::var("MAYBRAID_SKIP_CAMERA_DRAWS").unwrap_or_default())
		});
		&MASK
	}

	/// Only wood and foliage are directional casters.
	pub fn shadow() -> &'static Self {
		static MASK: std::sync::LazyLock<GroveDrawMask> = std::sync::LazyLock::new(|| {
			GroveDrawMask::parse(&std::env::var("MAYBRAID_SKIP_SHADOW_DRAWS").unwrap_or_default())
		});
		&MASK
	}

	fn parse(value: &str) -> Self {
		let mut mask = Self::default();
		for name in value.split(',').map(str::trim) {
			match name {
				"wood" => mask.wood = true,
				"foliage" => mask.foliage = true,
				"grass" => mask.grass = true,
				"body" => mask.body = true,
				"fringe" => mask.fringe = true,
				"coverage" => mask.coverage = true,
				"lighting" => mask.lighting = true,
				_ => {}
			}
		}
		mask
	}
}

#[cfg(test)]
mod mask_tests {
	use super::GroveDrawMask;

	#[test]
	fn camera_draw_masks_are_independent_and_opt_in() {
		for name in ["", "terrain", "firewood"] {
			let mask = GroveDrawMask::parse(name);
			assert!(!mask.wood && !mask.foliage && !mask.grass);
		}
		let mask = GroveDrawMask::parse("wood, terrain, grass");
		assert!(mask.wood && !mask.foliage && mask.grass);
		let mask = GroveDrawMask::parse("body, fringe, lighting, coverage");
		assert!(mask.body && mask.fringe && mask.lighting && mask.coverage);
		assert!(!mask.wood && !mask.foliage && !mask.grass);
		let mask = GroveDrawMask::parse("foliage");
		assert!(!mask.wood && mask.foliage && !mask.grass);
	}
}
