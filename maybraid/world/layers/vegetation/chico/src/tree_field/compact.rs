//! Permanent coverage uses the original leader, forks and crown anchors.
//! Fit only the paths between landmarks, without building the full GPU graph.

use bevy::prelude::*;
use vegetation_groves::{AuthoredGrovePlant, AuthoredSpecies};
use vegetation_tree_field::{
	BranchDescriptor, LeafDescriptor, TreePlant, LEAF_GEOMETRY_BALL, LEAF_GEOMETRY_HANGING,
	LEAF_GEOMETRY_PALM_FROND, PARENT_NONE,
};

fn conifer(species: AuthoredSpecies) -> bool {
	matches!(
		species,
		AuthoredSpecies::FriendsConifer
			| AuthoredSpecies::NorthernConifer
			| AuthoredSpecies::LiamsConifer
			| AuthoredSpecies::TemperateConifer
	)
}

pub(super) fn trunk(
	source: &AuthoredGrovePlant,
	palette: Vec3,
) -> Result<Vec<BranchDescriptor>, String> {
	let wood = source.wood.as_ref().ok_or("missing authored wood")?;
	let palm = matches!(source.species, AuthoredSpecies::WaialeaPalm | AuthoredSpecies::DatePalm);
	let banyan =
		matches!(source.species, AuthoredSpecies::HonuBanyan | AuthoredSpecies::SopesBanyan);
	let spreading = !palm
		&& !conifer(source.species)
		&& (source.species != AuthoredSpecies::HighBushShoots
			|| source.varietal == "RareRiparianHighBush");
	let up = source.placement.rotation() * Vec3::Y;
	let across = source.placement.rotation() * Vec3::X;
	if wood.is_empty() {
		return Ok(Vec::new());
	}
	let mut top = (f32::NEG_INFINITY, 0);
	let mut arms = [(0.0, 0); 2];
	let mut props = [(0.0, 0); 2];
	for (i, branch) in wood.iter().enumerate() {
		let offset = branch.end - source.placement.translation;
		let height = offset.dot(up);
		if height > top.0 {
			top = (height, i);
		}
		if spreading {
			let reach = offset.dot(across);
			let side = usize::from(reach > 0.0);
			// Prefer wide, elevated forks over apron roots and fine twigs.
			let rank = reach.abs() * height * branch.start_radius;
			if rank > arms[side].0 {
				arms[side] = (rank, i);
			}
			if banyan && height <= 0.0 && wood.is_support(i) {
				let weight = offset.length_squared() * branch.end_radius;
				if weight > props[side].0 {
					props[side] = (weight, i);
				}
			}
		}
	}
	if !top.0.is_finite() {
		return Err("non-finite wood height".into());
	}

	// Splicing a new path adds at most its endpoint and one fork. A
	// descending prop also needs the exact shoulder where it leaves the arm.
	let mut paths = Vec::<(usize, bool)>::with_capacity(wood.len().min(24));
	let mut trace = |tip: usize, prop: bool| -> Result<(), String> {
		let start = paths.len();
		let mut slot = Some(tip);
		let mut descending = prop;
		while let Some(i) = slot {
			// Only compare with the few paths already retained. No scratch
			// table proportional to the entire source tree is needed.
			if let Some((_, split)) = paths[..start].iter_mut().find(|(slot, _)| *slot == i) {
				*split = true;
				break;
			}
			let shoulder = descending && !wood.is_support(i);
			descending &= !shoulder;
			paths.push((i, i == tip || shoulder));
			slot = wood.parent_index(i);
			if paths.len() > wood.len() {
				return Err("invalid compact wood ancestry".into());
			}
		}
		paths[start..].reverse();
		Ok(())
	};
	trace(top.1, false)?;
	for (weight, foot) in props {
		if weight > 0.0 {
			trace(foot, true)?;
		}
	}
	// Large banyans with two braces already have two structural forks.
	let arm_count = if props.iter().all(|(weight, _)| *weight > 0.0) { 1 } else { 2 };
	arms.sort_unstable_by(|a, b| b.0.total_cmp(&a.0));
	for (rank, tip) in arms.into_iter().take(arm_count) {
		if rank > 0.0 {
			trace(tip, false)?;
		}
	}
	if palm && paths.len() > 2 {
		let middle = (paths.len() - 1) / 2;
		paths[middle].1 = true;
	}

	let mut branches = Vec::<BranchDescriptor>::with_capacity(paths.iter().filter(|p| p.1).count());
	let mut start = 0;
	for (end, &(tip, split)) in paths.iter().enumerate() {
		if !split {
			continue;
		}
		let base = wood.get(paths[start].0).ok_or("missing compact branch")?;
		let last = wood.get(tip).ok_or("missing compact tip")?;
		let parent = base
			.parent
			.map(|id| {
				branches.iter().position(|b| b.branch_id == id).ok_or("missing compact parent")
			})
			.transpose()?;
		let parent_index = parent.map_or(PARENT_NONE, |index| index as u32);
		// Keep the transverse displacement of the middle joint. The far
		// three-ring tube samples this Hermite curve at exactly t = 1/2.
		let axis = last.end - base.start;
		let middle = paths[(start + end) / 2].0;
		let joint = wood.get(middle).ok_or("missing compact bend")?;
		let bend = if start == end {
			wood.bend(tip)
		} else {
			let offset = joint.end - base.start;
			let along = axis.normalize_or_zero();
			(offset - along * offset.dot(along)).clamp_length_max(axis.length() * 0.35)
		};
		branches.push(
			BranchDescriptor {
				p0: base.start,
				p1: base.start + axis * 0.5 + bend,
				p2: last.end,
				parent_index,
				major_parent: parent_index,
				parent_t: 1.0,
				depth: parent.map_or(0, |index| branches[index].depth + 1),
				root_radius_m: base.start_radius,
				tip_radius_m: last.end_radius,
				stiffness: 1.0,
				keep_rank: f32::MAX,
				branch_id: last.id,
				palette,
				..Default::default()
			}
			.with_tangents(axis + 4.0 * bend, axis - 4.0 * bend),
		);
		start = end + 1;
	}
	super::junction::join(&mut branches);
	Ok(branches)
}

#[derive(Clone, Copy)]
struct Crown {
	min: Vec3,
	max: Vec3,
	palette: Vec3,
	count: u32,
}

impl Crown {
	const EMPTY: Self = Self {
		min: Vec3::splat(f32::INFINITY),
		max: Vec3::splat(f32::NEG_INFINITY),
		palette: Vec3::ZERO,
		count: 0,
	};

	fn add(&mut self, leaf: &LeafDescriptor) {
		// Temperate conifers use short analytic fronds on each whorl.
		// Their axes are directions, whereas a ball's axes include scale.
		let (min, max) = if leaf.geometry == LEAF_GEOMETRY_PALM_FROND {
			leaf.world_kit_bounds()
		} else {
			let span = (leaf.axis_x.abs() + leaf.axis_y.abs() + leaf.axis_z.abs()) * 0.7;
			(leaf.origin - span, leaf.origin + span)
		};
		self.min = self.min.min(min);
		self.max = self.max.max(max);
		self.palette += leaf.palette;
		self.count += 1;
	}

	fn leaf(self, id: u32, scale: Vec3) -> LeafDescriptor {
		let radii = ((self.max - self.min) * scale).max(Vec3::splat(0.01));
		LeafDescriptor::authored(
			0,
			0,
			id,
			LEAF_GEOMETRY_BALL,
			(self.min + self.max) * 0.5,
			Vec3::X * radii.x,
			Vec3::Y * radii.y,
			Vec3::Z * radii.z,
			self.palette / self.count as f32,
		)
	}
}

// Keep real curved fronds. Taking every nth original frond can sample the
// same compass direction from each ring, leaving half the fan empty.
fn palm_fan(leaves: &mut Vec<LeafDescriptor>) {
	if leaves.len() <= 8 {
		return;
	}
	let mut fan = [None; 8];
	for leaf in leaves.iter() {
		let delta = leaf.palm_spine(1.0) - leaf.origin;
		let sector = ((delta.z.atan2(delta.x) / std::f32::consts::TAU + 0.5) * 8.0) as usize % 8;
		let lift = if sector % 2 == 0 { delta.y } else { -delta.y };
		let rank = delta.xz().length() + lift * 0.5;
		let slot = &mut fan[sector];
		if slot.is_none_or(|(best, _)| rank > best) {
			*slot = Some((rank, *leaf));
		}
	}
	*leaves = fan.into_iter().flatten().map(|(_, leaf)| leaf).collect();
}

pub(super) fn simplify(plant: &mut TreePlant, source: &AuthoredGrovePlant) {
	let leaves = &mut plant.leaves;
	let spire = conifer(source.species);
	if matches!(
		source.species,
		AuthoredSpecies::WaialeaPalm | AuthoredSpecies::DatePalm | AuthoredSpecies::PalmBush
	) {
		palm_fan(leaves);
	} else if leaves.len() > 3 || spire {
		let mut low = Vec3::splat(f32::INFINITY);
		let mut high = Vec3::splat(f32::NEG_INFINITY);
		let mut fringe = [None; 2];
		for leaf in leaves.iter() {
			if leaf.geometry == LEAF_GEOMETRY_HANGING {
				let side = usize::from(leaf.origin.x > plant.descriptor.root.x);
				if fringe[side].is_none_or(|saved: LeafDescriptor| leaf.size_m > saved.size_m) {
					fringe[side] = Some(*leaf);
				}
			} else {
				low = low.min(leaf.origin);
				high = high.max(leaf.origin);
			}
		}
		let center = (low + high) * 0.5;
		let small = plant.descriptor.height_m < 6.0 && source.varietal != "RareRiparianHighBush";
		let mut groups = [Crown::EMPTY; 5];
		for leaf in leaves.iter().filter(|leaf| leaf.geometry != LEAF_GEOMETRY_HANGING) {
			let level = (leaf.origin.y - low.y) / (high.y - low.y).max(0.01);
			let index = if spire {
				((level * 5.0) as usize).min(4)
			} else if small {
				0
			} else if level > 0.78 {
				// A high cap bridges the gaps between the four lower masses.
				4
			} else {
				usize::from(leaf.origin.x > center.x) + 2 * usize::from(leaf.origin.z > center.z)
			};
			groups[index].add(leaf);
		}
		// Release full kit storage now, before other plants in this grove
		// are simplified and packed into the permanent coverage field.
		*leaves = Vec::with_capacity(7);
		for (i, group) in groups.iter().enumerate().filter(|(_, g)| g.count > 0) {
			let scale = if spire {
				// The shader's three whorls reach 0.7 horizontally and 0.5
				// vertically. Overlap their seams and sharpen the upper tiers.
				let width = 0.70 - 0.16 * (i as f32 / 4.0).powi(2);
				Vec3::new(width, 1.05, width)
			} else {
				Vec3::new(0.59, 0.74, 0.59)
			};
			// Keep IDs exact through the f32 color varying, and independent
			// of the plant ID used by the distance-thinning hash.
			let id = ((plant.descriptor.seed & 0x000f_ffff) << 3) | i as u32;
			leaves.push(group.leaf(id, scale));
		}

		// Attach the original drapes to the new lower lobes, never to an
		// empty patch of air where a removed leaf cluster used to be.
		let count = leaves.len();
		for mut spray in fringe.into_iter().flatten() {
			let distance = |leaf: &LeafDescriptor| leaf.origin.distance_squared(spray.origin);
			let Some(anchor) =
				leaves[..count].iter().min_by(|a, b| distance(a).total_cmp(&distance(b)))
			else {
				continue;
			};
			let local = vegetation_shaders::wesl::tuft::lower_attachment(anchor.leaf_id, false);
			spray.origin = anchor.origin
				+ anchor.axis_x * local.x
				+ anchor.axis_y * local.y
				+ anchor.axis_z * local.z;
			if spray.world_kit_bounds().0.y >= plant.descriptor.root.y {
				leaves.push(spray);
			}
		}
	}
	for leaf in leaves {
		leaf.parent_branch = if plant.branches.is_empty() { PARENT_NONE } else { 0 };
		let (min, max) = leaf.world_kit_bounds();
		plant.descriptor.aabb_min = plant.descriptor.aabb_min.min(min);
		plant.descriptor.aabb_max = plant.descriptor.aabb_max.max(max);
	}
}

#[cfg(test)]
mod tests;
