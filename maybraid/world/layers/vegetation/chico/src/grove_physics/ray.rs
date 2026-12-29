//! Nonresident wood uses one BVH leaf per plant. Only leaves touched by a
//! sweep visit the original graph, with the same capsule policy as Avian.

use std::collections::{HashMap, HashSet};
use std::sync::{Arc, Mutex, PoisonError, RwLock};

use avian3d::parry::{
	bounding_volume::{Aabb, BoundingVolume},
	math::Pose,
	partitioning::{Bvh, TraversalAction},
	query::{Ray, RayCast},
	shape::Capsule,
};
use bevy::prelude::{Dir3, Entity, Quat, Vec3, Vec3Swizzles};
use bevy::shape::Aabb3d;
use lod::gen::Id;
use lod_avian::{DistantHit, DistantQuery};
use vegetation_groves::AuthoredGrovePlant;

use super::{capsule, TreeKey};
use crate::DEFAULT_FOREST_GROVE_TILE_XZ;

const MAX_REQUESTS: usize = 16;
const LOOKAHEAD_M: f32 = 20.0;

pub(super) struct RayIndex {
	sentinel: Entity,
	index: RwLock<Index>,
	requests: Mutex<Vec<Vec3>>,
}

struct Leaf {
	key: TreeKey,
	plants: Arc<[AuthoredGrovePlant]>,
	index: usize,
	pose: Pose,
}

#[derive(Default)]
struct Index {
	bvh: Bvh,
	leaves: Vec<Option<Leaf>>,
	free: Vec<u32>,
	groves: HashMap<Id, Vec<u32>>,
	excluded: HashSet<TreeKey>,
	coverage: Vec<Aabb3d>,
}

impl RayIndex {
	pub(super) fn new(sentinel: Entity) -> Self {
		Self {
			sentinel,
			index: RwLock::default(),
			requests: Mutex::new(Vec::with_capacity(MAX_REQUESTS)),
		}
	}

	pub(super) fn insert(&self, id: Id, plants: Arc<[AuthoredGrovePlant]>) {
		let mut index = self.index.write().unwrap_or_else(PoisonError::into_inner);
		index.remove(id);
		let mut slots = Vec::new();
		for (i, plant) in plants.iter().enumerate() {
			let Some((min, max)) = plant.collision_bounds() else { continue };
			let slot = index.free.pop().unwrap_or_else(|| {
				index.leaves.push(None);
				(index.leaves.len() - 1) as u32
			});
			index.bvh.insert(Aabb::new(min, max), slot);
			index.leaves[slot as usize] = Some(Leaf {
				key: TreeKey { grove: id, plant: plant.stable_id() },
				plants: plants.clone(),
				index: i,
				pose: Pose::IDENTITY,
			});
			slots.push(slot);
		}
		index.groves.insert(id, slots);
	}

	pub(super) fn remove(&self, id: Id) {
		self.index.write().unwrap_or_else(PoisonError::into_inner).remove(id);
	}

	/// Actor admission also needs plants excluded from distant casts.
	/// The callback runs under the read lock and must not update this index.
	pub(super) fn nearby(
		&self,
		min: Vec3,
		max: Vec3,
		mut visit: impl FnMut(TreeKey, usize, Vec3, Vec3),
	) {
		let index = self.index.read().unwrap_or_else(PoisonError::into_inner);
		let area = Aabb::new(min, max);
		index.bvh.traverse(|node| {
			let bounds = node.aabb();
			if !bounds.intersects(&area) {
				return TraversalAction::Prune;
			}
			if let Some(leaf) = node.leaf_data().and_then(|i| index.leaves[i as usize].as_ref()) {
				visit(leaf.key, leaf.index, bounds.mins, bounds.maxs);
			}
			TraversalAction::Continue
		});
	}

	pub(super) fn exclude(&self, key: TreeKey, excluded: bool) {
		let mut index = self.index.write().unwrap_or_else(PoisonError::into_inner);
		if excluded {
			index.excluded.insert(key);
		} else {
			index.excluded.remove(&key);
		}
	}

	/// Translation and rotation relative to the authored placement, never
	/// relative to the previous update. Move the broad phase with the skeleton.
	pub(super) fn set_pose(&self, key: TreeKey, translation: Vec3, rotation: Quat) {
		let mut index = self.index.write().unwrap_or_else(PoisonError::into_inner);
		let Index { groves, leaves, bvh, .. } = &mut *index;
		let Some(slots) = groves.get(&key.grove) else { return };
		for &slot in slots {
			let Some(leaf) = &mut leaves[slot as usize] else { continue };
			if leaf.key != key {
				continue;
			}
			let plant = &leaf.plants[leaf.index];
			let Some((min, max)) = plant.collision_bounds() else { continue };
			let pivot = plant.placement.translation;
			leaf.pose = Pose::from_parts(pivot + translation - rotation * pivot, rotation);
			bvh.insert(Aabb::new(min, max).transform_by(&leaf.pose), slot);
		}
	}

	pub(super) fn set_coverage(&self, regions: Vec<Aabb3d>) {
		self.index.write().unwrap_or_else(PoisonError::into_inner).coverage = regions;
	}

	pub(super) fn clear(&self) {
		*self.index.write().unwrap_or_else(PoisonError::into_inner) = Index::default();
		self.requests.lock().unwrap_or_else(PoisonError::into_inner).clear();
	}

	pub(super) fn take_requests(&self) -> Vec<Vec3> {
		self.requests.lock().unwrap_or_else(PoisonError::into_inner).drain(..).collect()
	}

	fn request(&self, point: Vec3) {
		let tile = |p: Vec3| (p.xz() / DEFAULT_FOREST_GROVE_TILE_XZ).floor();
		let mut requests = self.requests.lock().unwrap_or_else(PoisonError::into_inner);
		if requests.len() < MAX_REQUESTS && !requests.iter().any(|&p| tile(p) == tile(point)) {
			requests.push(point);
		}
	}
}

impl Index {
	fn remove(&mut self, id: Id) {
		if let Some(slots) = self.groves.remove(&id) {
			for slot in slots {
				self.bvh.remove(slot);
				self.leaves[slot as usize] = None;
				self.free.push(slot);
			}
		}
	}

	/// Extend the covered prefix across overlapping actor regions in any order.
	/// Each region is complete at all heights. Inset by the sweep radius so
	/// the surface cannot enter unresolved space ahead of the center.
	fn first_gap(&self, ray: &Ray, distance: f32, radius: f32) -> Option<f32> {
		let mut covered = 0.0;
		loop {
			let previous = covered;
			for region in &self.coverage {
				let min = Vec3::new(region.min.x + radius, -f32::MAX, region.min.z + radius);
				let max = Vec3::new(region.max.x - radius, f32::MAX, region.max.z - radius);
				if min.x > max.x || min.z > max.z {
					continue;
				}
				if let Some((enter, exit)) = Aabb::new(min, max).clip_ray_parameters(ray) {
					if enter <= covered {
						covered = covered.max(exit);
						if covered >= distance {
							return None;
						}
					}
				}
			}
			if previous == covered {
				return Some(covered);
			}
		}
	}
}

impl DistantQuery for RayIndex {
	fn cast(
		&self,
		origin: Vec3,
		direction: Dir3,
		distance: f32,
		radius: f32,
	) -> Option<DistantHit> {
		let index = self.index.read().unwrap_or_else(PoisonError::into_inner);
		let ray = Ray::new(origin, *direction);
		let pending = index.first_gap(&ray, distance, radius);
		let mut limit = pending.unwrap_or(distance);
		let mut nearest = None;
		index.bvh.traverse(|node| {
			if node.aabb().loosened(radius).cast_local_ray(&ray, limit, true).is_none() {
				return TraversalAction::Prune;
			}
			let Some(slot) = node.leaf_data() else { return TraversalAction::Continue };
			let Some(leaf) = &index.leaves[slot as usize] else { return TraversalAction::Prune };
			if index.excluded.contains(&leaf.key) {
				return TraversalAction::Prune;
			}

			let local = ray.inverse_transform_by(&leaf.pose);
			for edge in leaf.plants[leaf.index].collision_edges() {
				let (a, b, r) = capsule(edge);
				let shape = Capsule::new(a, b, r + radius);
				if let Some(hit) = shape.cast_local_ray_and_get_normal(&local, limit, true) {
					limit = hit.time_of_impact;
					nearest = Some(DistantHit::Solid {
						distance: limit,
						normal: (leaf.pose.rotation * hit.normal).normalize_or(-ray.dir),
						entity: self.sentinel,
					});
					if limit == 0.0 {
						return TraversalAction::EarlyExit;
					}
				}
			}
			TraversalAction::Continue
		});
		// Unresolved space wins ties, including an overlap at the origin.
		if pending == Some(limit) {
			self.request(ray.point_at((limit + LOOKAHEAD_M).min(distance)));
			return Some(DistantHit::Pending { distance: limit });
		}
		nearest
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use vegetation_groves::palm_shade::PalmShadeCell;
	use vegetation_groves::{GroveCellVariant, GroveExtent, PalmShade};

	fn region(min_x: f32, max_x: f32) -> Aabb3d {
		Aabb3d::from_min_max(Vec3::new(min_x, 0.0, -500.0), Vec3::new(max_x, 1.0, 500.0))
	}

	#[test]
	fn only_contiguous_coverage_can_certify_a_clear_sweep() {
		let index = RayIndex::new(Entity::PLACEHOLDER);
		let origin = Vec3::Y * 20.0;
		assert_eq!(
			index.cast(origin, Dir3::X, 0.0, 0.0),
			Some(DistantHit::Pending { distance: 0.0 })
		);
		index.set_coverage(vec![region(40.0, 150.0), region(-25.0, 50.0), region(160.0, 300.0)]);
		assert_eq!(index.cast(origin, Dir3::X, 150.0, 0.0), None);
		assert_eq!(index.cast(origin, Dir3::Y, 2000.0, 1.0), None);
		for _ in 0..2 {
			assert_eq!(
				index.cast(origin, Dir3::X, 300.0, 1.0),
				Some(DistantHit::Pending { distance: 149.0 })
			);
		}
		assert_eq!(index.take_requests(), [origin, origin + Vec3::X * 169.0]);
		assert!(index.take_requests().is_empty());
		index.clear();
		for i in 0..100 {
			index.cast(Vec3::X * (i as f32 * 100.0), Dir3::X, 50.0, 0.0);
		}
		assert_eq!(index.take_requests().len(), MAX_REQUESTS);
	}

	#[test]
	fn cast_follows_shared_palm_through_exclusion_pose_and_retirement() -> anyhow::Result<()> {
		let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(100.0, 1.0, 100.0));
		let site =
			GroveCellVariant::new(PalmShadeCell::TowerWaialeaPalm, Vec3::new(10.0, 0.0, 20.0), 1.0);
		let grove = PalmShade::from_placements(&[site], Default::default(), &extent, 4);
		let plants: Arc<[_]> = grove.gpu_authored_plants().into();
		let plant = &plants[0];
		let edge = plant.collision_edges().next().ok_or_else(|| anyhow::anyhow!("no trunk"))?;
		let center = (edge.start + edge.end) * 0.5;
		let pivot = plant.placement.translation;
		let key = TreeKey { grove: Id::Universal, plant: plant.stable_id() };
		let index = RayIndex::new(Entity::PLACEHOLDER);
		index.insert(key.grove, plants.clone());
		index.set_coverage(vec![region(-2000.0, 500.0)]);
		let origin = center - Vec3::X * 1000.0;
		let cast = |radius| index.cast(origin, Dir3::X, 1100.0, radius);
		let ray = cast(0.0).ok_or_else(|| anyhow::anyhow!("missed trunk"))?;
		assert!(matches!(ray, DistantHit::Solid { normal, entity, .. }
			if normal.x < 0.0 && entity == Entity::PLACEHOLDER));
		assert!(matches!(cast(0.5), Some(DistantHit::Solid { distance, .. })
			if distance < ray.distance() - 0.49));
		assert!(index.cast(origin, Dir3::X, ray.distance() - 0.1, 0.0).is_none());
		assert!(matches!(index.cast(center, Dir3::X, 0.0, 0.0),
			Some(DistantHit::Solid { distance: 0.0, normal, .. }) if normal == Vec3::NEG_X));
		index.set_coverage(vec![region(-2000.0, 50.0)]);
		assert_eq!(cast(0.0), Some(ray));
		assert!(index.take_requests().is_empty());
		index.set_coverage(vec![region(-2000.0, -500.0)]);
		assert!(matches!(cast(0.0), Some(DistantHit::Pending { distance })
			if distance < ray.distance()));
		index.set_coverage(vec![region(-2000.0, 500.0)]);

		let other = TreeKey { grove: Id::from_cell(region(-500.0, 0.0)), ..key };
		index.insert(other.grove, plants.clone());
		index.set_pose(other, Vec3::NEG_X * 200.0, Quat::IDENTITY);
		assert!(matches!(cast(0.0), Some(DistantHit::Solid { distance, .. })
			if (ray.distance() - distance - 200.0).abs() < 0.001));
		index.remove(other.grove);

		index.exclude(key, true);
		assert!(cast(0.0).is_none());
		let delta = Vec3::Z * 200.0;
		let turn = Quat::from_rotation_z(std::f32::consts::FRAC_PI_2);
		index.set_pose(key, delta, turn);
		let moved = pivot + delta + turn * (center - pivot);
		let mut visits = Vec::new();
		index.nearby(moved, moved, |key, i, min, max| {
			assert!(min.cmple(moved).all() && max.cmpge(moved).all());
			visits.push((key, i));
		});
		assert_eq!(visits, [(key, 0)]);
		index.exclude(key, false);
		assert!(cast(0.0).is_none());
		let overlap = || index.cast(moved, Dir3::Y, 0.0, 0.0);
		assert!(matches!(overlap(), Some(DistantHit::Solid { distance: 0.0, .. })));
		index.insert(key.grove, plants);
		assert!(overlap().is_none());
		assert_eq!(cast(0.0), Some(ray));
		index.remove(key.grove);
		assert!(cast(0.0).is_none());
		Ok(())
	}
}
