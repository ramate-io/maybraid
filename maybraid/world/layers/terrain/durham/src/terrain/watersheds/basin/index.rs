//! Compact broadphase for cold leaf discovery. The secondary test still
//! uses the complete grading, shoreline and history support of each feature.
use super::{BasinPlan, Bounds2, Vec2};

#[derive(Debug, Clone, Default)]
pub(super) struct FeatureIndex {
	side: usize,
	slots: Vec<Vec<usize>>,
}

impl FeatureIndex {
	fn tiles(&self, owner: Bounds2, query: Bounds2) -> impl Iterator<Item = usize> {
		let side = self.side;
		let tile = |p: Vec2| {
			((p - owner.min) / owner.extent() * side as f32)
				.floor()
				.clamp(Vec2::ZERO, Vec2::splat((side - 1) as f32))
				.as_uvec2()
		};
		let lo = tile(query.min);
		let hi = tile(query.max);
		(lo.y..=hi.y).flat_map(move |z| (lo.x..=hi.x).map(move |x| z as usize * side + x as usize))
	}

	pub(super) fn build(plan: &BasinPlan) -> Self {
		const TILE_M: f32 = 5120.0;
		const MAX_SIDE: usize = 32;
		let side =
			((plan.bounds.extent().max_element() / TILE_M).ceil() as usize).clamp(1, MAX_SIDE);
		let mut index = Self { side, slots: vec![Vec::new(); side * side] };
		for (i, f) in plan.features.iter().enumerate() {
			for tile in index.tiles(plan.bounds, f.max_effect_bounds).collect::<Vec<_>>() {
				index.slots[tile].push(i);
			}
		}
		index
	}

	pub(super) fn candidates(&self, plan: &BasinPlan, query: Bounds2) -> Vec<usize> {
		if self.side == 0 {
			return Vec::new();
		}
		let mut hits: Vec<_> = self
			.tiles(plan.bounds, query)
			.flat_map(|i| self.slots[i].iter().copied())
			.collect();
		hits.sort_unstable();
		hits.dedup();
		hits
	}
}
