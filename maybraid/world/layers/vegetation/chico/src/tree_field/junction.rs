//! Join the parent-first visual graph after fitting its bends. Never infer
//! ancestry from nearby wood or modify the collision skeleton.
use vegetation_tree_field::{BranchDescriptor, PARENT_NONE};

/// The primary growth direction favors girth, then alignment. A thin
/// offshoot, a reversal or a distinct attachment gets a collar instead.
fn continuation(parent: &BranchDescriptor, child: &BranchDescriptor) -> Option<f32> {
	let width = parent.tip_radius_m.max(child.root_radius_m);
	if parent.p2.distance_squared(child.p0) > 1e-8
		|| parent.tip_radius_m.min(child.root_radius_m) < 0.55 * width
		|| width < 1e-4
	{
		return None;
	}
	let alignment = parent.tangent_end.try_normalize()?.dot(child.tangent_start.try_normalize()?);
	(alignment > -0.65).then_some(child.root_radius_m * (1.0 + 0.45 * alignment))
}

/// Both the full and compact catalogs have parent indices local to the plant
/// here. Only the winning child changes the parent's tip cross section.
pub(super) fn join(branches: &mut [BranchDescriptor]) {
	// Compact trees fit on the stack. Allocate scratch only for larger
	// graphs during a detail upgrade.
	let mut small: [Option<(f32, usize)>; 12] = [None; 12];
	let mut large;
	let leaders = if branches.len() <= small.len() {
		&mut small[..branches.len()]
	} else {
		large = vec![None; branches.len()];
		&mut large[..]
	};
	for (i, child) in branches.iter().enumerate() {
		if child.parent_index == PARENT_NONE {
			continue;
		}
		let p = child.parent_index as usize;
		if let Some(score) = continuation(&branches[p], child) {
			if leaders[p].is_none_or(|(best, _)| score > best) {
				leaders[p] = Some((score, i));
			}
		}
	}
	for (p, leader) in leaders.iter().enumerate() {
		let Some((_, i)) = *leader else { continue };
		let (parents, children) = branches.split_at_mut(i);
		let parent = &mut parents[p];
		let child = &mut children[0];
		let before = parent.tangent_end;
		let after = child.tangent_start;
		let axis = (before.normalize() + after.normalize()).normalize();
		let turn = axis.cross(before.normalize()).length();
		// Limit transverse change on long straight chords, while retaining
		// the authored derivatives away from this joint.
		let tangent = axis * before.length().min(after.length()).min(0.8 / turn.max(1e-6));
		parent.tangent_end = tangent;
		child.tangent_start = tangent;
		child.p0 = parent.p2;
		let radius = 0.5 * (parent.tip_radius_m + child.root_radius_m);
		parent.tip_radius_m = radius;
		child.root_radius_m = radius;
	}

	// Propagate a radial reference and bark coordinate down the tree. Using
	// world-up independently on every ring flips the bark near verticals.
	for i in 0..branches.len() {
		let (parents, children) = branches.split_at_mut(i);
		let child = &mut children[0];
		let p = child.parent_index as usize;
		if let Some(parent) = parents.get(p) {
			if !matches!(leaders[p], Some((_, winner)) if winner == i)
				&& parent.p2.distance_squared(child.p0) < 1e-8
			{
				child.collar = 0.18;
			}
			child.twist = parent.bark_end();
			child.guide_start = parent.guide_end;
		}
		child.transport_guide();
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::math::{Vec2, Vec3};
	use vegetation_shaders::wesl::woody_surface_vertex;
	use vegetation_tree_field::PlantDescriptor;

	#[test]
	fn bent_leader_preserves_the_ring_in_wind_and_only_the_fork_flares() {
		let tip = Vec3::Y * 3.;
		let root = BranchDescriptor {
			p2: tip,
			root_radius_m: 0.6,
			tip_radius_m: 0.45,
			..Default::default()
		}
		.with_tangents(tip + Vec3::X, tip - Vec3::X);
		let limb = |axis: Vec3, radius: f32| {
			BranchDescriptor {
				parent_index: 0,
				p0: tip,
				p2: tip + axis,
				root_radius_m: radius,
				tip_radius_m: 0.12,
				..Default::default()
			}
			.with_tangents(axis, axis + Vec3::Z)
		};
		let mut offset = limb(Vec3::Y, 0.55);
		offset.p0 -= Vec3::Y * 0.1;
		let mut branches = [root, limb(Vec3::X, 0.25), limb(Vec3::Y + Vec3::Z, 0.4), offset];
		join(&mut branches);
		let [parent, fork, leader, other] = branches;
		assert!(fork.collar > 0.);
		assert_eq!(leader.collar, 0.);
		assert_eq!(other.collar, 0.);
		assert_eq!(other.p0, offset.p0);
		assert_eq!(parent.guide_end, leader.guide_start);
		assert_ne!(leader.guide_start, 0);
		assert_eq!(parent.bark_end(), leader.twist);
		let mut plant = PlantDescriptor::inactive().with_authored_geometry();
		plant.root = Vec3::ZERO;
		plant.aabb_max = Vec3::splat(6.);
		for wind in [Vec2::ZERO, Vec2::new(-1.8, 2.4)] {
			let a = parent.world_sample(&branches, &plant, 1., wind);
			let b = leader.world_sample(&branches, &plant, 0., wind);
			for i in 0..8 {
				let angle = i as f32 / 8.;
				let p = woody_surface_vertex(a, parent.tip_radius_m, angle);
				let q = woody_surface_vertex(b, leader.root_radius_m, angle);
				assert!(p.distance(q) < 1e-5);
			}
		}
	}
}
