//! Grove-local silhouettes at the existing massive world scale.
//! These wrappers own cache identity; isolated species and other groves keep their presets.

use procedural_common::{CountPair, UnitRange, UsizeRange};
use sbs_trees::{
	HonuBanyan, HonuBanyanParams, JungleStorybookTree, JungleStorybookTreeParams, QuantizedPlant,
	SopesBanyan, SopesBanyanParams,
};

pub(super) struct MassiveSope;
impl QuantizedPlant for MassiveSope {
	type Unit = SopesBanyan;
	fn build_unit(num: u32) -> (Self::Unit, f32) {
		let mut p = SopesBanyanParams::default();
		let h = p.geometry.scale.stalk_height;
		p.geometry.scale.stalk_height = h;
		p.geometry.scale.canopy_height = h * 0.80;
		p.geometry.scale.stalk_base_radius = h * 0.028;
		p.geometry.rings.layout = CountPair::new(4, 6);
		p.geometry.rings.height_range = UnitRange::new(0.50, 0.94);
		p.geometry.projection.length_fraction_of_height = UnitRange::new(0.10, 0.23);
		p.geometry.growth.depth = UsizeRange::new(2, 5);
		p.geometry.growth.descender_threshold = 0.08;
		p.geometry.leaf_ball_factor = 0.28;
		let (unit, size) = p.into_unit_from_num(num);
		(unit.build(), size)
	}
}

pub(super) struct MassiveHonu;
impl QuantizedPlant for MassiveHonu {
	type Unit = HonuBanyan;
	fn build_unit(num: u32) -> (Self::Unit, f32) {
		let mut p = HonuBanyanParams::default();
		let h = p.geometry.scale.tree_height;
		p.geometry.scale.tree_height = h;
		p.geometry.scale.stalk_height_fraction = 0.56;
		p.geometry.scale.stalk_radius_fraction = 0.032;
		p.geometry.rings.layout = CountPair::new(3, 6);
		p.geometry.rings.height_range = UnitRange::new(0.68, 0.96);
		p.geometry.projection.length_fraction_of_height = UnitRange::new(0.14, 0.58);
		p.geometry.growth.depth = UsizeRange::new(2, 4);
		p.geometry.growth.descender_threshold = 0.06;
		p.geometry.leaf_ball_factor = 0.23;
		p.growth_spawn_fraction = 0.12;
		p.jungle_growth_radius_scale = h * 0.025;
		let (unit, size) = p.into_unit_from_num(num);
		(unit.build(), size)
	}
}

pub(super) struct MassiveStorybook;
impl QuantizedPlant for MassiveStorybook {
	type Unit = JungleStorybookTree;
	fn build_unit(num: u32) -> (Self::Unit, f32) {
		let mut p = JungleStorybookTreeParams::default();
		let h = p.geometry.height();
		p.geometry.scale.tree_height = h;
		p.geometry.scale.stalk_height_fraction = 0.62;
		p.geometry.scale.stalk_base_radius = Some(h * 0.026);
		p.geometry.rings.height_range = UnitRange::new(0.50, 0.98);
		p.geometry.rings.spacing = 0.21;
		p.geometry.rings.anchors_per_ring = 4;
		p.geometry.projection.span_fraction_of_height = UnitRange::new(0.06, 0.42);
		p.geometry.growth.branch_depth = 4;
		p.geometry.growth.branch_base_radius_fraction_of_stalk = 0.32;
		p.geometry.growth.branch_radius_child_scale_lo = 0.63;
		p.geometry.growth.branch_radius_child_scale_hi = 0.78;
		p.geometry.canopy.leaf_radius_fraction = 0.16;
		p.geometry.canopy.outer_foliage_distance_fraction = 0.35;
		p.growth_spawn_fraction = 0.14;
		p.jungle_growth_radius_scale = h * 0.025;
		let (unit, size) = p.into_unit_from_num(num);
		(unit.build(), size)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use vegetation_components::VegetationComponents;

	#[test]
	fn painterly_jungle_profiles_generate_deterministic_wood() -> anyhow::Result<()> {
		for num in [0, 17] {
			let a = MassiveSope::build_unit(num).0;
			let b = MassiveSope::build_unit(num).0;
			assert_eq!(a.authored_wood(), b.authored_wood());
			assert!((a.geometry.scale.stalk_height - 1.0).abs() < 1e-6);
			let a = MassiveHonu::build_unit(num).0;
			let b = MassiveHonu::build_unit(num).0;
			assert_eq!(a.authored_wood(), b.authored_wood());
			assert!((a.geometry.scale.tree_height - 1.0).abs() < 1e-6);
			let a = MassiveStorybook::build_unit(num).0;
			let b = MassiveStorybook::build_unit(num).0;
			assert_eq!(a.authored_wood(), b.authored_wood());
			assert!((a.geometry.height() - 1.0).abs() < 1e-6);
		}
		Ok(())
	}
}
