//! Small permanent silhouette for a streamed tree. Keep the authored plant
//! identity and crown distribution, without walking or packing the branch graph.

use bevy::prelude::*;
use vegetation_groves::AuthoredGrovePlant;
use vegetation_tree_field::{
	BranchDescriptor, LeafDescriptor, TreePlant, LEAF_GEOMETRY_BALL, LEAF_GEOMETRY_HANGING,
	LEAF_GEOMETRY_PALM_FROND, PARENT_NONE,
};

pub(super) fn trunk(
	source: &AuthoredGrovePlant,
	palette: Vec3,
) -> Result<Vec<BranchDescriptor>, String> {
	let wood = source.wood.as_ref().ok_or("missing authored wood")?;
	// Decode and pose each local edge just once.
	let mut base = None;
	let mut top = None;
	for branch in wood.iter() {
		if branch.parent.is_none()
			&& base.is_none_or(|b: vegetation_components::WoodBranch| {
				branch.start_radius.total_cmp(&b.start_radius).is_ge()
			})
		{
			base = Some(branch);
		}
		if top.is_none_or(|p: Vec3| branch.end.y.total_cmp(&p.y).is_ge()) {
			top = Some(branch.end);
		}
	}
	let Some(top) = top else { return Ok(Vec::new()) };
	let base = base.ok_or("missing root branch")?;
	let radius = base.start_radius.max(base.end_radius);
	Ok(vec![BranchDescriptor {
		p0: base.start,
		p1: (base.start + top) * 0.5,
		p2: top,
		root_radius_m: radius,
		tip_radius_m: radius * 0.32,
		stiffness: 1.0,
		keep_rank: radius * 2.0,
		branch_id: base.id,
		palette,
		..Default::default()
	}])
}

pub(super) fn simplify(plant: &mut TreePlant) {
	let root = plant.descriptor.root;
	let mut center = Vec3::ZERO;
	plant.leaves.retain(|leaf| leaf.geometry != LEAF_GEOMETRY_HANGING);
	for leaf in &plant.leaves {
		center += leaf.origin;
	}
	if !plant.leaves.is_empty() {
		center /= plant.leaves.len() as f32;
		if let Some(trunk) = plant.branches.first_mut() {
			if center.y > trunk.p0.y {
				trunk.p2 = center;
				trunk.p1 = (trunk.p0 + center) * 0.5;
			}
		}
	}
	let parent = if plant.branches.is_empty() { PARENT_NONE } else { 0 };
	if plant.leaves.iter().any(|l| l.geometry == LEAF_GEOMETRY_PALM_FROND) {
		// Preserve the analytic fan. Take a distributed subset of the fronds.
		let stride = plant.leaves.len().div_ceil(8);
		plant.leaves = plant.leaves.iter().step_by(stride).copied().collect();
	} else if plant.leaves.len() > 3 {
		// Tall narrow crowns split vertically, wide ones in plan. Keep a
		// single mass on short shrubs, where four lobes would be subpixel.
		let height = plant.descriptor.height_m;
		let narrow = height > 3.0 * plant.descriptor.crown_radius_m;
		let mut groups = [(Vec3::splat(f32::MAX), Vec3::splat(f32::MIN), Vec3::ZERO, 0u32); 4];
		for leaf in &plant.leaves {
			let index = if height < 6.0 {
				0
			} else if narrow {
				((leaf.origin.y - root.y) / height * 4.0).clamp(0.0, 3.0) as usize
			} else {
				(leaf.origin.x > center.x) as usize + 2 * (leaf.origin.z > center.z) as usize
			};
			let (min, max, color, count) = &mut groups[index];
			let span = (leaf.axis_x.abs() + leaf.axis_y.abs() + leaf.axis_z.abs()) * 0.8;
			*min = min.min(leaf.origin - span);
			*max = max.max(leaf.origin + span);
			*color += leaf.palette;
			*count += 1;
		}
		plant.leaves.clear();
		for (i, (min, max, color, count)) in groups.into_iter().enumerate() {
			if count == 0 {
				continue;
			}
			let radii = ((max - min) * 0.46).max(Vec3::splat(0.01));
			plant.leaves.push(LeafDescriptor::authored(
				0,
				parent,
				i as u32,
				LEAF_GEOMETRY_BALL,
				(min + max) * 0.5,
				Vec3::X * radii.x,
				Vec3::Y * radii.y,
				Vec3::Z * radii.z,
				color / count as f32,
			));
		}
	}
	for leaf in &mut plant.leaves {
		leaf.parent_branch = parent;
		let (min, max) = leaf.world_kit_bounds();
		plant.descriptor.aabb_min = plant.descriptor.aabb_min.min(min);
		plant.descriptor.aabb_max = plant.descriptor.aabb_max.max(max);
	}
}
