//! Bound the island census and use finer samples only on enclosed components.
use super::*;
use std::{cmp::Reverse, collections::BinaryHeap};

pub(super) struct Survey {
	pub(super) origin: Vec2,
	pub(super) pitch: f32,
	pub(super) width: usize,
	pub(super) heights: Vec<f32>,
	pub(super) sea: f32,
}

impl Survey {
	pub(super) fn refined_routes(
		&self,
		bowls: &[Ellipse],
		sample: &impl Fn(Vec2) -> f32,
	) -> Vec<Outlet> {
		// Spend the fine sampling budget only on the largest enclosed
		// components. Recheck their coastline at the finer resolution.
		let mut islands = self.islands();
		islands.sort_by_key(|c| Reverse(c.len()));
		let mut routes = Vec::new();
		for component in islands.into_iter().take(MAX_ISLANDS) {
			let mut min = Vec2::splat(f32::INFINITY);
			let mut max = Vec2::splat(f32::NEG_INFINITY);
			for i in component {
				min = min.min(self.position(i));
				max = max.max(self.position(i));
			}
			let pad = Vec2::splat(2.0 * self.pitch);
			let origin = min - pad;
			let extent = max + pad - origin;
			let step = LOCAL_PITCH_M.max(extent.max_element() / LOCAL_SIDE as f32);
			let dims = (extent / step).ceil().as_uvec2();
			let mut local = Survey {
				origin,
				pitch: step,
				width: dims.x as usize,
				sea: self.sea,
				heights: Vec::new(),
			};
			for i in 0..(dims.x * dims.y) as usize {
				let p = local.position(i);
				let inside = bowls.iter().any(|b| b.radial_norm(p) < 1.0);
				local.heights.push(if inside { sample(p) } else { f32::INFINITY });
			}
			routes.extend(local.routes());
		}
		routes.sort_by(|a, b| b.runoff.total_cmp(&a.runoff));
		routes
	}

	pub(super) fn position(&self, i: usize) -> Vec2 {
		self.origin + self.pitch * Vec2::new((i % self.width) as f32, (i / self.width) as f32)
	}

	fn neighbors(&self, i: usize) -> impl Iterator<Item = usize> + '_ {
		let w = self.width;
		[
			i.wrapping_sub(w + 1),
			i.wrapping_sub(w),
			i.wrapping_sub(w - 1),
			i.wrapping_sub(1),
			i + 1,
			i + w - 1,
			i + w,
			i + w + 1,
		]
		.into_iter()
		.filter(move |&j| j < self.heights.len() && (j % w).abs_diff(i % w) <= 1)
	}

	// A dry diagonal is a land bridge. Touching the unsurveyed exterior
	// disqualifies the entire component, including thin peninsulas.
	fn islands(&self) -> Vec<Vec<usize>> {
		let mut seen = vec![false; self.heights.len()];
		let mut result = Vec::new();
		for i in 0..seen.len() {
			if seen[i] || !self.heights[i].is_finite() || self.heights[i] <= self.sea {
				continue;
			}
			seen[i] = true;
			let mut component = vec![i];
			let mut enclosed = true;
			let mut cursor = 0;
			while cursor < component.len() {
				let p = component[cursor];
				cursor += 1;
				if self.neighbors(p).count() != 8 {
					enclosed = false;
				}
				for j in self.neighbors(p) {
					if !self.heights[j].is_finite() {
						enclosed = false;
					} else if !seen[j] && self.heights[j] > self.sea {
						component.push(j);
						seen[j] = true;
					}
				}
			}
			if enclosed && component.len() as f32 * self.pitch.powi(2) >= MIN_LAND_M2 {
				result.push(component);
			}
		}
		result
	}

	/// Grow a least-cost forest inland from every shore. Penalize cuts
	/// through divides, then accumulate runoff in reverse settlement order.
	/// Positive costs give every cell a unique, earlier receiver.
	fn routes(&self) -> Vec<Outlet> {
		let mut queue = BinaryHeap::new();
		let count = self.heights.len();
		let mut cost = vec![f32::INFINITY; count];
		let mut next = vec![usize::MAX; count];
		let mut area = vec![self.pitch.powi(2); count];
		let mut upstream = vec![Vec::new(); count];
		let mut land = vec![false; count];
		for i in self.islands().into_iter().flatten() {
			land[i] = true;
			if let Some(j) = self
				.neighbors(i)
				.filter(|&j| self.heights[j] <= self.sea)
				.min_by(|&a, &b| self.heights[a].total_cmp(&self.heights[b]))
			{
				cost[i] = 0.0;
				next[i] = j;
				queue.push(Reverse((0u32, i)));
			}
		}
		let mut order = Vec::new();
		while let Some(Reverse((bits, i))) = queue.pop() {
			if bits != cost[i].to_bits() {
				continue;
			}
			// Follow the steepest available descent. In depressions
			// retain the least-cost spill path to an earlier receiver.
			if cost[i] > 0.0 {
				let slope = |j: usize| {
					(self.heights[i] - self.heights[j])
						/ self.position(i).distance(self.position(j))
				};
				if let Some(j) = self
					.neighbors(i)
					.filter(|&j| cost[j] < cost[i] && self.heights[j] < self.heights[i])
					.max_by(|&a, &b| slope(a).total_cmp(&slope(b)))
				{
					next[i] = j;
				}
			}
			order.push(i);
			for j in self.neighbors(i) {
				if !land[j] {
					continue;
				}
				let cut = (self.heights[i] - self.heights[j]).max(0.0);
				let candidate =
					cost[i] + self.position(i).distance(self.position(j)) + cut * CUT_COST;
				if candidate < cost[j] {
					cost[j] = candidate;
					next[j] = i;
					queue.push(Reverse((candidate.to_bits(), j)));
				}
			}
		}
		let mut mouths = Vec::new();
		let mut length = vec![0.0f32; count];
		for &i in order.iter().rev() {
			let j = next[i];
			if self.heights[j] <= self.sea {
				if area[i] >= MIN_RUNOFF_M2 && length[i] >= MIN_LENGTH_M {
					mouths.push(i);
				}
			} else {
				area[j] += area[i];
				length[j] = length[j].max(length[i] + self.position(i).distance(self.position(j)));
				upstream[j].push(i);
			}
		}
		// Collapse chains into reaches, retaining significant tributaries.
		// A short side arm still contributes its runoff to the main stem.
		let mut routes = Vec::new();
		for i in mouths {
			let mouth = self.position(next[i]);
			let mut pending = vec![(i, mouth)];
			let mut branches = Vec::new();
			while let Some((head, join)) = pending.pop() {
				let mut path = vec![join];
				let mut cursor = head;
				loop {
					path.push(self.position(cursor));
					let arms = &mut upstream[cursor];
					arms.sort_by(|&a, &b| area[b].total_cmp(&area[a]).then(a.cmp(&b)));
					let Some(&primary) = arms.first() else { break };
					let mut feeds = vec![primary];
					for &j in arms.iter().skip(1) {
						if area[j] >= BRANCH_AREA_M2
							&& length[j] >= 2.0 * self.pitch
							&& branches.len() + pending.len() + feeds.len() + 1 < MAX_BRANCHES
						{
							feeds.push(j);
						}
					}
					if feeds.len() > 1 {
						pending.extend(feeds.into_iter().map(|j| (j, self.position(cursor))));
						break;
					}
					cursor = primary;
				}
				path.reverse();
				branches.push(Branch { path, runoff: area[head] });
			}
			routes.push(Outlet { mouth, runoff: area[i], branches });
		}
		routes
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn diagonal_land_bridge_and_unresolved_shore_exclude_peninsulas() {
		let mut grid = Survey {
			origin: Vec2::ZERO,
			width: 15,
			pitch: 200.0,
			heights: vec![-4.0; 225],
			sea: 0.0,
		};
		for z in 3..12 {
			for x in 3..12 {
				grid.heights[z * 15 + x] = 100.0;
			}
		}
		assert_eq!(grid.islands().len(), 1);
		assert!(!grid.routes().is_empty());
		grid.heights[32] = f32::INFINITY;
		assert!(grid.islands().is_empty());
		for i in 0..3 {
			grid.heights[i * 16] = 1.0;
		}
		assert!(grid.islands().is_empty());
		assert!(grid.routes().is_empty());
	}
}
