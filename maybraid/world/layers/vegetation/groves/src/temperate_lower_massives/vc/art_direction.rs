//! Distinct grove-local temperate silhouettes: low-fork oak, upright storybook,
//! and sparse head-trained umbrellas. The shared built tree drives both arms and physics.

use crate::grove::unit_build_noise;
use crate::temperate_lower_massives::{
	LOWER_MASSIVE_BRAID_OAK, LOWER_MASSIVE_STORYBOOK, RARE_LOWER_MASSIVE_RORY,
};
use procedural_common::{BuildWithNoise, UnitRange};
use sbs_trees::{
	BraidOakTree, BraidOakTreeParams, QuantizedPlant, RorysHeadTrained, RorysHeadTrainedParams,
	StorybookTree, StorybookTreeParams,
};

pub(super) struct LowerMassiveOak;
impl QuantizedPlant for LowerMassiveOak {
	type Unit = BraidOakTree;
	fn build_unit(num: u32) -> (Self::Unit, f32) {
		let mut p = BraidOakTreeParams::default();
		p.geometry = LOWER_MASSIVE_BRAID_OAK.build_with_noise(unit_build_noise(num));
		let h = p.geometry.height();
		p.geometry.scale.stalk_height_fraction = 0.64;
		p.geometry.scale.stalk_base_radius = Some(h * 0.036);
		p.geometry.rings.height_range = UnitRange::new(0.32, 0.95);
		p.geometry.rings.spacing = 0.23;
		p.geometry.rings.anchors_per_ring = 3;
		p.geometry.projection.span_fraction_of_height = UnitRange::new(0.08, 0.60);
		p.geometry.growth.branch_depth = 4;
		p.geometry.growth.branch_base_radius_fraction_of_stalk = 0.43;
		p.geometry.growth.branch_radius_child_scale_lo = 0.64;
		p.geometry.growth.branch_radius_child_scale_hi = 0.80;
		p.geometry.canopy.leaf_radius_fraction = 0.15;
		p.geometry.canopy.outer_foliage_distance_fraction = 0.35;
		let (unit, size) = p.into_unit_from_num(num);
		(unit.build(), size)
	}
}

pub(super) struct LowerMassiveStorybook;
impl QuantizedPlant for LowerMassiveStorybook {
	type Unit = StorybookTree;
	fn build_unit(num: u32) -> (Self::Unit, f32) {
		let mut p = StorybookTreeParams::default();
		p.geometry = LOWER_MASSIVE_STORYBOOK.build_with_noise(unit_build_noise(num));
		p.geometry.scale.stalk_height_fraction = 0.74;
		p.geometry.rings.height_range = UnitRange::new(0.44, 0.98);
		p.geometry.rings.spacing = 0.22;
		p.geometry.rings.anchors_per_ring = 3;
		p.geometry.projection.span_fraction_of_height = UnitRange::new(0.06, 0.40);
		p.geometry.growth.branch_depth = 4;
		p.geometry.growth.branch_base_radius_fraction_of_stalk = 0.30;
		p.geometry.growth.branch_radius_child_scale_lo = 0.63;
		p.geometry.growth.branch_radius_child_scale_hi = 0.78;
		p.geometry.canopy.leaf_radius_fraction = 0.16;
		p.geometry.canopy.outer_foliage_distance_fraction = 0.35;
		let (unit, size) = p.into_unit_from_num(num);
		(unit.build(), size)
	}
}

pub(super) struct RareLowerMassiveRory;
impl QuantizedPlant for RareLowerMassiveRory {
	type Unit = RorysHeadTrained;
	fn build_unit(num: u32) -> (Self::Unit, f32) {
		let mut p = RorysHeadTrainedParams::default();
		p.geometry = RARE_LOWER_MASSIVE_RORY.build_with_noise(unit_build_noise(num));
		p.geometry.scale.stalk_height_fraction = 0.78;
		p.geometry.rings.anchors_per_ring = 5;
		p.geometry.projection.span_fraction_of_height = UnitRange::new(0.32, 0.52);
		p.geometry.growth.branch_depth = 3;
		p.geometry.growth.branch_radius_child_scale_lo = 0.62;
		p.geometry.growth.branch_radius_child_scale_hi = 0.77;
		p.geometry.canopy.leaf_radius_fraction = 0.14;
		let (unit, size) = p.into_unit_from_num(num);
		(unit.build(), size)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use vegetation_components::VegetationComponents;

	#[test]
	fn painterly_temperate_profiles_generate_deterministic_wood() -> anyhow::Result<()> {
		for num in [0, 17] {
			let a = LowerMassiveOak::build_unit(num).0;
			let b = LowerMassiveOak::build_unit(num).0;
			assert_eq!(a.authored_wood(), b.authored_wood());
			assert!((a.geometry.height() - 1.0).abs() < 1e-6);
			let a = LowerMassiveStorybook::build_unit(num).0;
			let b = LowerMassiveStorybook::build_unit(num).0;
			assert_eq!(a.authored_wood(), b.authored_wood());
			assert!((a.geometry.height() - 1.0).abs() < 1e-6);
			let a = RareLowerMassiveRory::build_unit(num).0;
			let b = RareLowerMassiveRory::build_unit(num).0;
			assert_eq!(a.authored_wood(), b.authored_wood());
			assert!((a.geometry.height() - 1.0).abs() < 1e-6);
		}
		Ok(())
	}
}
