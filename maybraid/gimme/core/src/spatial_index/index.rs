//! Type-agnostic multi-resolution spatial index ([RFC-142 §3.1]).
//!
//! The only indexed shape is an AABB. Each object is stored in the canonical
//! cells it intersects at the coarsest level that can bound it, so a large
//! AABB does not fan out across a fine grid.

use std::collections::{HashMap, HashSet as CellSet};

use bevy_math::{DVec3, IVec3};
use bevy_platform::collections::HashSet;
use bevy_shape::{Aabb3d, IntersectsVolume};

use crate::error::SpatialIndexError;

use super::grid::{BaseScale, Level};

type GridKey = (Level, IVec3);

/// Implicit multi-resolution grid keyed by `(Level, IVec3)` slots.
#[derive(Debug, Clone)]
pub struct SpatialIndex<Id> {
	base_scale: BaseScale,
	cells: HashMap<GridKey, CellSet<Id>>,
	bounds: HashMap<Id, Aabb3d>,
	id_cells: HashMap<Id, Vec<GridKey>>,
	max_level: Level,
	/// Conservative world bounds. Removing a host can leave extra empty cells
	/// in this envelope, but cannot exclude a live host.
	envelope: Option<Aabb3d>,
}

impl<Id> SpatialIndex<Id>
where
	Id: Copy + Eq + std::hash::Hash + Ord,
{
	pub fn new(base_scale: DVec3) -> Result<Self, SpatialIndexError> {
		Ok(Self {
			base_scale: BaseScale::new(base_scale)?,
			cells: HashMap::new(),
			bounds: HashMap::new(),
			id_cells: HashMap::new(),
			max_level: 0,
			envelope: None,
		})
	}

	pub fn base_scale(&self) -> DVec3 {
		self.base_scale.as_dvec3()
	}

	pub fn len(&self) -> usize {
		self.bounds.len()
	}

	pub fn is_empty(&self) -> bool {
		self.bounds.is_empty()
	}

	pub fn cell_count(&self) -> usize {
		self.cells.len()
	}

	pub fn max_level(&self) -> Level {
		self.max_level
	}

	pub fn get(&self, id: Id) -> Option<Aabb3d> {
		self.bounds.get(&id).copied()
	}

	fn intersecting_cells(&self, bounds: &Aabb3d) -> Vec<GridKey> {
		let level = self.base_scale.insertion_level(bounds);
		let mut keys = Vec::new();
		self.base_scale.for_each_coord(bounds, level, |coord| keys.push((level, coord)));
		keys
	}

	pub fn insert(&mut self, id: Id, bounds: Aabb3d) -> Result<(), SpatialIndexError> {
		if self.bounds.contains_key(&id) {
			self.remove(id);
		}

		let keys = self.intersecting_cells(&bounds);
		self.max_level = self.max_level.max(keys.first().map(|(level, _)| *level).unwrap_or(0));
		for key in &keys {
			self.cells.entry(*key).or_default().insert(id);
		}

		let envelope = self.envelope.get_or_insert(bounds);
		envelope.min = envelope.min.min(bounds.min);
		envelope.max = envelope.max.max(bounds.max);
		self.bounds.insert(id, bounds);
		self.id_cells.insert(id, keys);
		Ok(())
	}

	pub fn remove(&mut self, id: Id) -> Option<Aabb3d> {
		let keys = self.id_cells.remove(&id)?;
		for key in keys {
			if let Some(bucket) = self.cells.get_mut(&key) {
				bucket.remove(&id);
				if bucket.is_empty() {
					self.cells.remove(&key);
				}
			}
		}
		if self.id_cells.is_empty() {
			self.envelope = None;
		}
		self.bounds.remove(&id)
	}

	pub fn iter_all(&self) -> impl Iterator<Item = (Id, Aabb3d)> + '_ {
		let mut ids: Vec<_> = self.bounds.keys().copied().collect();
		ids.sort();
		ids.into_iter()
			.filter_map(|id| self.bounds.get(&id).copied().map(|bounds| (id, bounds)))
	}

	/// Union intersecting ids into `out` without sorting or an extra hit `Vec`.
	///
	/// `out` is also the uniqueness filter, so refresh/cull fills can reuse
	/// their destination `HashSet` across several AABBs. The
	/// [`crate::SpatialIndexQuery`] impl forwards here.
	pub fn extend_intersecting(&self, region: Aabb3d, out: &mut HashSet<Id>) {
		self.extend_intersecting_in(region, BaseScale::levels_through(self.max_level), out);
	}

	/// All objects whose AABB intersects `region`, including larger objects
	/// stored at coarser levels than the query itself.
	///
	/// Results are sorted by `Id` for deterministic replay. Prefer
	/// [`Self::extend_intersecting`] when the caller only needs the set. The
	/// [`crate::SpatialIndexQuery`] impl forwards here.
	pub fn query(&self, region: Aabb3d) -> Vec<Id> {
		let mut ids = HashSet::new();
		self.extend_intersecting(region, &mut ids);
		let mut result: Vec<_> = ids.into_iter().collect();
		result.sort();
		result
	}

	pub fn query_iter(
		&self,
		region: Aabb3d,
		levels: impl IntoIterator<Item = Level>,
	) -> impl Iterator<Item = (Id, Aabb3d)> + '_ {
		self.query_pairs(region, levels).into_iter()
	}

	pub fn sub_index(
		&self,
		region: Aabb3d,
		levels: impl IntoIterator<Item = Level>,
	) -> Result<SpatialIndex<Id>, SpatialIndexError> {
		let mut sub = SpatialIndex::new(self.base_scale.as_dvec3())?;
		for (id, bounds) in self.query_pairs(region, levels) {
			sub.insert(id, bounds)?;
		}
		Ok(sub)
	}

	/// Cull slabs span far beyond the loaded world, especially in Y. Only
	/// clip cell enumeration. Exact hit tests keep the original region.
	fn grid_region(&self, region: Aabb3d) -> Option<Aabb3d> {
		let envelope = self.envelope?;
		if !envelope.intersects(&region) {
			return None;
		}
		let mut clipped = region;
		clipped.min = clipped.min.max(envelope.min);
		clipped.max = clipped.max.min(envelope.max);
		Some(clipped)
	}

	fn extend_intersecting_in(
		&self,
		region: Aabb3d,
		levels: impl IntoIterator<Item = Level>,
		out: &mut HashSet<Id>,
	) {
		let Some(grid_region) = self.grid_region(region) else { return };
		for level in levels {
			self.base_scale.for_each_coord(&grid_region, level, |coord| {
				let Some(bucket) = self.cells.get(&(level, coord)) else {
					return;
				};
				for &id in bucket {
					if out.contains(&id) {
						continue;
					}
					let Some(&bounds) = self.bounds.get(&id) else {
						continue;
					};
					if bounds.intersects(&region) {
						out.insert(id);
					}
				}
			});
		}
	}

	fn query_pairs(
		&self,
		region: Aabb3d,
		levels: impl IntoIterator<Item = Level>,
	) -> Vec<(Id, Aabb3d)> {
		let mut seen = CellSet::new();
		let mut result = Vec::new();

		let Some(grid_region) = self.grid_region(region) else { return Vec::new() };
		for level in levels {
			self.base_scale.for_each_coord(&grid_region, level, |coord| {
				let Some(bucket) = self.cells.get(&(level, coord)) else {
					return;
				};
				for &id in bucket {
					if !seen.insert(id) {
						continue;
					}
					let Some(&bounds) = self.bounds.get(&id) else {
						continue;
					};
					if bounds.intersects(&region) {
						result.push((id, bounds));
					}
				}
			});
		}

		result.sort_by_key(|(id, _)| *id);
		result
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use anyhow::Result;
	use bevy_math::Vec3;

	fn index() -> Result<SpatialIndex<u32>> {
		Ok(SpatialIndex::new(DVec3::ONE)?)
	}

	fn aabb(min: [f32; 3], max: [f32; 3]) -> Aabb3d {
		Aabb3d::from_min_max(Vec3::from_array(min), Vec3::from_array(max))
	}

	#[test]
	fn tall_slabs_match_exact_hits_across_moves_and_removals() -> Result<()> {
		let mut idx = SpatialIndex::new(DVec3::new(64., 4096., 64.))?;
		let slab = aabb([-500., -1_000_000., -500.], [0., 1_000_000., 0.]);
		assert!(idx.grid_region(slab).is_none());
		// Include an exact tile boundary, a coarse volume spanning levels,
		// an elevated object and a miss in the same horizontal cell.
		idx.insert(1, aabb([0., -1., -4.], [1., 1., -2.]))?;
		idx.insert(2, aabb([-650., -30., -600.], [-300., 10., -400.]))?;
		idx.insert(3, aabb([-20., 9000., -5.], [-10., 9002., -3.]))?;
		idx.insert(4, aabb([1., 5., -50.], [4., 10., -10.]))?;
		let clipped = idx.grid_region(slab).unwrap();
		assert_eq!((clipped.min.y, clipped.max.y), (-30., 9002.));
		let check = |idx: &SpatialIndex<u32>| {
			for region in [slab, aabb([-700., -5., -700.], [-500., 0., -400.])] {
				let expected: Vec<_> =
					idx.iter_all().filter(|(_, b)| b.intersects(&region)).collect();
				assert_eq!(
					idx.query_iter(region, 0..=idx.max_level()).collect::<Vec<_>>(),
					expected
				);
				let mut union = HashSet::from_iter([99]);
				idx.extend_intersecting(region, &mut union);
				let ids = expected.iter().map(|&(id, _)| id).chain([99]);
				assert_eq!(union, HashSet::from_iter(ids));
			}
		};
		check(&idx);
		idx.remove(3);
		idx.insert(4, aabb([-5., -16000., -5.], [-1., -15999., -1.]))?;
		check(&idx);
		for id in [1, 2, 4] {
			idx.remove(id);
		}
		assert!(idx.grid_region(slab).is_none());
		idx.insert(1, aabb([15., 2., 5.], [16., 3., 6.]))?;
		assert!(idx.grid_region(slab).is_none());
		check(&idx);
		Ok(())
	}

	#[test]
	fn insertion_level_boundaries() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))?;
		idx.insert(2, aabb([0.0, 0.0, 0.0], [2.0, 1.0, 1.0]))?;
		assert_eq!(idx.len(), 2);
		Ok(())
	}

	#[test]
	fn large_object_uses_coarse_cells() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [2.0, 1.0, 1.0]))?;
		assert_eq!(idx.cell_count(), 2);
		assert_eq!(idx.max_level(), 1);
		Ok(())
	}

	#[test]
	fn query_finds_coarse_hosts_from_a_small_region() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [4.0, 4.0, 4.0]))?;
		let hits = idx.query(aabb([0.1, 0.1, 0.1], [0.2, 0.2, 0.2]));
		assert_eq!(hits, vec![1]);
		Ok(())
	}

	#[test]
	fn query_deduplicates_multi_cell_object() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [2.0, 1.0, 1.0]))?;
		let hits: Vec<_> = idx.query_iter(aabb([0.0, 0.0, 0.0], [2.0, 1.0, 1.0]), [1]).collect();
		assert_eq!(hits.len(), 1);
		assert_eq!(hits[0].0, 1);
		Ok(())
	}

	#[test]
	fn exact_aabb_filter_excludes_non_intersecting() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([1.0, 0.0, 0.0], [1.1, 1.0, 1.0]))?;
		let hits: Vec<_> = idx.query_iter(aabb([0.0, 0.0, 0.0], [0.5, 1.0, 1.0]), [0]).collect();
		assert!(hits.is_empty());
		Ok(())
	}

	#[test]
	fn query_across_levels() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))?;
		idx.insert(2, aabb([0.0, 0.0, 0.0], [2.0, 2.0, 2.0]))?;
		let hits: Vec<_> = idx.query_iter(aabb([0.0, 0.0, 0.0], [2.0, 2.0, 2.0]), [0, 1]).collect();
		assert_eq!(hits.len(), 2);
		Ok(())
	}

	#[test]
	fn deterministic_replay() -> Result<()> {
		let mut idx = index()?;
		idx.insert(3, aabb([1.0, 0.0, 0.0], [2.0, 1.0, 1.0]))?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))?;
		idx.insert(2, aabb([0.5, 0.0, 0.0], [1.5, 1.0, 1.0]))?;
		let region = aabb([0.0, 0.0, 0.0], [2.0, 2.0, 2.0]);
		let a: Vec<_> = idx.query_iter(region, [0]).collect();
		let b: Vec<_> = idx.query_iter(region, [0]).collect();
		assert_eq!(a, b);
		assert_eq!(a.iter().map(|(id, _)| *id).collect::<Vec<_>>(), vec![1, 2, 3]);
		Ok(())
	}

	#[test]
	fn sub_index_materializes_subset() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))?;
		idx.insert(2, aabb([5.0, 0.0, 0.0], [6.0, 1.0, 1.0]))?;
		let sub = idx.sub_index(aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]), [0])?;
		assert_eq!(sub.len(), 1);
		assert_eq!(sub.get(1), Some(aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])));
		assert_eq!(sub.get(2), None);
		Ok(())
	}

	#[test]
	fn update_moves_buckets() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))?;
		idx.insert(1, aabb([5.0, 0.0, 0.0], [6.0, 1.0, 1.0]))?;
		let near: Vec<_> = idx.query_iter(aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]), [0]).collect();
		let far: Vec<_> = idx.query_iter(aabb([5.0, 0.0, 0.0], [6.0, 1.0, 1.0]), [0]).collect();
		assert!(near.is_empty());
		assert_eq!(far.len(), 1);
		Ok(())
	}

	#[test]
	fn remove_clears_buckets() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))?;
		assert_eq!(idx.remove(1), Some(aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])));
		assert!(idx.query(aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0])).is_empty());
		assert_eq!(idx.cell_count(), 0);
		Ok(())
	}

	fn sorted(out: &HashSet<u32>) -> Vec<u32> {
		let mut got: Vec<_> = out.iter().copied().collect();
		got.sort();
		got
	}

	fn query_union(idx: &SpatialIndex<u32>, regions: &[Aabb3d]) -> Vec<u32> {
		let mut expected = HashSet::new();
		for region in regions {
			expected.extend(idx.query(*region));
		}
		sorted(&expected)
	}

	#[test]
	fn extend_intersecting_unions_without_duplicates() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))?;
		idx.insert(2, aabb([1.5, 0.0, 0.0], [2.5, 1.0, 1.0]))?;
		let mut out = HashSet::new();
		idx.extend_intersecting(aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]), &mut out);
		idx.extend_intersecting(aabb([0.0, 0.0, 0.0], [3.0, 1.0, 1.0]), &mut out);
		assert_eq!(
			sorted(&out),
			query_union(
				&idx,
				&[aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]), aabb([0.0, 0.0, 0.0], [3.0, 1.0, 1.0])]
			)
		);
		Ok(())
	}

	#[test]
	fn extend_intersecting_preserves_existing_ids() -> Result<()> {
		let mut idx = index()?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))?;
		idx.insert(2, aabb([1.5, 0.0, 0.0], [2.5, 1.0, 1.0]))?;
		let mut out = HashSet::from_iter([1, 99]);
		idx.extend_intersecting(aabb([1.4, 0.0, 0.0], [2.6, 1.0, 1.0]), &mut out);
		assert_eq!(sorted(&out), vec![1, 2, 99]);
		Ok(())
	}

	#[test]
	fn extend_intersecting_overlapping_regions_match_query_union() -> Result<()> {
		let mut idx = index()?;
		idx.insert(3, aabb([1.0, 0.0, 0.0], [2.0, 1.0, 1.0]))?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))?;
		idx.insert(2, aabb([0.5, 0.0, 0.0], [1.5, 1.0, 1.0]))?;
		idx.insert(9, aabb([8.0, 0.0, 0.0], [9.0, 1.0, 1.0]))?;
		let regions =
			[aabb([0.0, 0.0, 0.0], [1.2, 2.0, 2.0]), aabb([0.8, 0.0, 0.0], [2.0, 2.0, 2.0])];
		let mut out = HashSet::new();
		for region in regions {
			idx.extend_intersecting(region, &mut out);
		}
		assert_eq!(sorted(&out), query_union(&idx, &regions));
		assert_eq!(query_union(&idx, &regions), vec![1, 2, 3]);
		Ok(())
	}

	#[test]
	fn extend_intersecting_dedups_span_and_coarse_hosts() -> Result<()> {
		let mut idx = index()?;
		// Spans two level-1 cells (extent 2 on X).
		idx.insert(7, aabb([0.0, 0.0, 0.0], [2.0, 1.0, 1.0]))?;
		// Coarse host stored above the query's own cells.
		idx.insert(8, aabb([0.0, 0.0, 0.0], [4.0, 4.0, 4.0]))?;
		let regions =
			[aabb([0.1, 0.1, 0.1], [0.2, 0.2, 0.2]), aabb([1.1, 0.1, 0.1], [1.9, 0.2, 0.2])];
		let mut out = HashSet::from_iter([99]);
		for region in regions {
			idx.extend_intersecting(region, &mut out);
		}
		let mut expected = HashSet::from_iter([99]);
		expected.extend(query_union(&idx, &regions));
		assert_eq!(sorted(&out), sorted(&expected));
		assert_eq!(query_union(&idx, &regions), vec![7, 8]);
		Ok(())
	}

	#[test]
	fn query_is_sorted_and_matches_pair_walk() -> Result<()> {
		let mut idx = index()?;
		idx.insert(3, aabb([1.0, 0.0, 0.0], [2.0, 1.0, 1.0]))?;
		idx.insert(1, aabb([0.0, 0.0, 0.0], [1.0, 1.0, 1.0]))?;
		idx.insert(2, aabb([0.5, 0.0, 0.0], [1.5, 1.0, 1.0]))?;
		let region = aabb([0.0, 0.0, 0.0], [2.0, 2.0, 2.0]);
		let a = idx.query(region);
		let b = idx.query(region);
		assert_eq!(a, b);
		assert_eq!(a, vec![1, 2, 3]);
		assert_eq!(
			a,
			idx.query_iter(region, 0..=idx.max_level())
				.map(|(id, _)| id)
				.collect::<Vec<_>>()
		);
		Ok(())
	}
}
