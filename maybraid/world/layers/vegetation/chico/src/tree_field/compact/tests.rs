use bevy::prelude::*;
use vegetation_groves::jungle_massives::JungleMassivesCell;
use vegetation_groves::palm_shade::PalmShadeCell;
use vegetation_groves::{
	AuthoredSpecies, GroveCellVariant, GroveExtent, JungleMassives, PalmShade,
};
use vegetation_tree_field::{
	LeafDescriptor, LeafTemplate, PlantDescriptor, TreePlant, WoodLod, LEAF_GEOMETRY_BALL,
	LEAF_GEOMETRY_PALM_FROND, PARENT_NONE,
};

use crate::tree_field::{authored::AuthoredGroveCatalog, owner_settings};
use crate::ForestGroveTile;

#[test]
fn compact_paths_keep_real_joints_and_grounded_supports() -> anyhow::Result<()> {
	let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(100., 1., 100.));
	let palm = GroveCellVariant::new(PalmShadeCell::TowerWaialeaPalm, Vec3::X * 10., 1.);
	let banyans = [
		GroveCellVariant::new(JungleMassivesCell::MassiveHonuBanyan, Vec3::X * 30., 1.),
		GroveCellVariant::new(JungleMassivesCell::MassiveSopesBanyan, Vec3::X * 60., 1.),
	];
	let tiles = [
		ForestGroveTile::PalmShade(PalmShade::from_placements(
			&[palm],
			Default::default(),
			&extent,
			4,
		)),
		ForestGroveTile::JungleMassives(JungleMassives::from_placements(
			&banyans,
			Default::default(),
			&extent,
			4,
		)),
	];
	let catalog =
		AuthoredGroveCatalog::build(&tiles, &owner_settings(), true).map_err(anyhow::Error::msg)?;
	let field = &catalog.field;
	assert_eq!(field.plants.len(), 3);
	// Compare at equal tessellation so this measures only source reduction.
	let vertices = |wood, leaves| {
		wood * WoodLod::Far.vertex_count() as usize
			+ leaves * LeafTemplate::vertex_count_for(WoodLod::Far) as usize
	};
	let compact = vertices(field.branches.len(), field.leaves.len());
	let full = vertices(catalog.detail_counts[1], catalog.detail_counts[2]);
	assert!(compact * 4 < full, "{compact} compact vertices vs {full} detailed");
	let mut supports = 0;
	for (source, descriptor) in catalog.plants.iter().zip(&field.plants) {
		let wood = source.wood.as_ref().ok_or_else(|| anyhow::anyhow!("missing source wood"))?;
		let branches = &field.branches
			[descriptor.branch_range().start as usize..descriptor.branch_range().end as usize];
		let leaves = &field.leaves
			[descriptor.leaf_range().start as usize..descriptor.leaf_range().end as usize];
		assert!(!leaves.is_empty() && leaves.len() <= 8);
		assert!(branches.len() < wood.len() && branches.len() <= 9);
		for branch in branches {
			let (i, original) = wood
				.iter()
				.enumerate()
				.find(|(_, b)| b.id == branch.branch_id)
				.ok_or_else(|| anyhow::anyhow!("missing original tip"))?;
			assert_eq!(original.end, branch.p2);
			if branch.parent_index != PARENT_NONE {
				let parent = &field.branches[branch.parent_index as usize];
				assert!(parent.p2.distance(branch.p0) < 0.001);
			}
			if wood.is_support(i) && branch.p2.y <= descriptor.root.y {
				assert!(branch.p0.y > descriptor.root.y);
				supports += 1;
			}
			let (lo, hi) = branch.authored_bounds();
			assert!(lo.cmpge(descriptor.aabb_min).all() && hi.cmple(descriptor.aabb_max).all());
		}
		if source.species == AuthoredSpecies::WaialeaPalm {
			assert_eq!(branches.len(), 2);
			assert!(leaves.iter().all(|leaf| leaf.geometry == LEAF_GEOMETRY_PALM_FROND));
		} else {
			assert!(branches.len() > 2);
		}
	}
	assert!(supports > 0);
	Ok(())
}

#[test]
fn conifer_whorls_narrow_even_on_a_cylindrical_source() {
	let mut plant = TreePlant {
		descriptor: PlantDescriptor::inactive(),
		branches: Vec::new(),
		leaves: Vec::new(),
	};
	for i in 0..10 {
		for x in [-2., 2.] {
			plant.leaves.push(LeafDescriptor::authored(
				0,
				PARENT_NONE,
				i,
				LEAF_GEOMETRY_BALL,
				Vec3::new(x, 4. + i as f32, 0.),
				Vec3::X,
				Vec3::Y,
				Vec3::Z,
				Vec3::Y,
			));
		}
	}
	let source = vegetation_groves::AuthoredGrovePlant {
		species: AuthoredSpecies::NorthernConifer,
		varietal: "test",
		variant: 0,
		placement: vegetation_components::Placement::IDENTITY,
		sticks: Vec::new(),
		wood: None,
		fronds: None,
		foliage: Vec::new(),
		stick_material: Default::default(),
		frond_material: Default::default(),
	};
	super::simplify(&mut plant, &source);
	assert_eq!(plant.leaves.len(), 5);
	assert!(plant.leaves.windows(2).all(|pair| {
		pair[0].origin.y < pair[1].origin.y && pair[0].axis_x.x > pair[1].axis_x.x
	}));
	assert!(plant.leaves.iter().all(|leaf| leaf.palette == Vec3::Y));
}
