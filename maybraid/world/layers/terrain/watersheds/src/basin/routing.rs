//! Bounded valley selection followed by locally fitted channel bends.

#[cfg(test)]
mod tests;

use crate::basin::BasinPlanningConfig;
use bevy_math::Vec2;
use procedural_common::Bounds2;

#[derive(Debug, Clone)]
pub struct ChannelBend {
	pub start: f32,
	pub end: f32,
	pub amplitude: f32,
	pub skew: f32,
	/// Surveyed bank distance from the valley axis; includes bank clearance.
	pub available_left: f32,
	pub available_right: f32,
	pub bank_clearance: f32,
	pub gradient: f32,
}

impl ChannelBend {
	fn offset(&self, distance: f32) -> f32 {
		let t = ((distance - self.start) / (self.end - self.start).max(0.001)).clamp(0.0, 1.0);
		let u = (t + self.skew * (std::f32::consts::PI * t).sin()).clamp(0.0, 1.0);
		self.amplitude * 16.0 * u * u * (1.0 - u) * (1.0 - u)
	}
}

#[derive(Debug, Clone)]
pub struct ValleyRoute {
	pub path: Vec<Vec2>,
	pub distances: Vec<f32>,
	pub levels: Vec<f32>,
	pub reference: Vec<f32>,
}

impl ValleyRoute {
	pub fn from_profile(path: Vec<Vec2>, levels: Vec<f32>, reference: Vec<f32>) -> Self {
		let mut distances = vec![0.0];
		for p in path.windows(2) {
			distances.push(distances.last().copied().unwrap_or(0.0) + p[0].distance(p[1]));
		}
		Self { path, distances, levels, reference }
	}
	pub fn length(&self) -> f32 {
		self.distances.last().copied().unwrap_or(0.0)
	}
	pub fn sample(&self, values: &[f32], distance: f32) -> f32 {
		Self::sample_values(&self.distances, values, distance)
	}
	pub fn sample_values(distances: &[f32], values: &[f32], distance: f32) -> f32 {
		if values.is_empty() {
			return 0.0;
		}
		let end = distances
			.partition_point(|&d| d < distance)
			.clamp(1, values.len().saturating_sub(1).max(1));
		if values.len() == 1 {
			return values[0];
		}
		let t = ((distance - distances[end - 1])
			/ (distances[end] - distances[end - 1]).max(0.001))
		.clamp(0.0, 1.0);
		values[end - 1] + (values[end] - values[end - 1]) * t
	}
	pub fn frame(&self, distance: f32) -> (Vec2, Vec2) {
		if self.path.len() < 2 {
			return (self.path.first().copied().unwrap_or(Vec2::ZERO), Vec2::X);
		}
		let end = self.distances.partition_point(|&d| d < distance).clamp(1, self.path.len() - 1);
		let t = ((distance - self.distances[end - 1])
			/ (self.distances[end] - self.distances[end - 1]).max(0.001))
		.clamp(0.0, 1.0);
		let tangent = |i: usize| {
			(self.path[(i + 1).min(self.path.len() - 1)] - self.path[i.saturating_sub(1)])
				.normalize_or_zero()
		};
		(
			self.path[end - 1].lerp(self.path[end], t),
			tangent(end - 1).lerp(tangent(end), t).normalize_or_zero(),
		)
	}
	pub fn survey(
		a: Vec2,
		b: Vec2,
		bounds: Bounds2,
		config: &BasinPlanningConfig,
		height: &impl Fn(Vec2) -> f32,
	) -> Vec<Vec2> {
		// Seven lateral candidates per station, solved jointly with a curvature
		// penalty. Independent minimum-height picks produced alternating elbows.
		const LANES: usize = 7;
		let budget = config.max_path_vertices.clamp(2, 192);
		let count = ((a.distance(b) / 1800.0).ceil() as usize + 1)
			.clamp(2, 17)
			.min((budget / 2).max(2));
		let axis = b - a;
		let side = Vec2::new(-axis.y, axis.x).normalize_or_zero();
		// Penalize bend angles and extra length, not raw world-space offsets.
		// Otherwise broad turns become prohibitively expensive on long reaches.
		let station_length = (axis.length() / (count - 1) as f32).max(1.0);
		let margin = config.correction_reserve.max(600.0) + 180.0;
		let mut candidates = Vec::with_capacity(count);
		let mut terrain = Vec::with_capacity(count);
		for i in 0..count {
			let t = i as f32 / (count - 1) as f32;
			let spread = (axis.length() * 0.28).min(config.allocation_size() * 0.30)
				* (std::f32::consts::PI * t).sin();
			let row: Vec<_> = (0..LANES)
				.map(|j| {
					(a + axis * t + side * spread * (j as f32 - 3.0) / 3.0)
						.clamp(bounds.min + Vec2::splat(margin), bounds.max - Vec2::splat(margin))
				})
				.collect();
			let heights: Vec<_> = row.iter().map(|&p| height(p)).collect();
			candidates.push(row);
			terrain.push(heights);
		}

		let local_cost = |i: usize, j: usize| {
			let min = terrain[i]
				.iter()
				.copied()
				.filter(|h| h.is_finite())
				.fold(f32::INFINITY, f32::min);
			let value = terrain[i][j];
			if value.is_finite() {
				(value - min).max(0.0) * 8.0
			} else {
				1.0e12
			}
		};
		let mut costs = vec![f32::INFINITY; LANES * LANES];
		let mut parents = vec![vec![3usize; LANES * LANES]; count];
		for j in 0..LANES {
			costs[3 * LANES + j] = local_cost(1, j)
				+ (candidates[1][j] - candidates[1][3]).length_squared() / station_length;
		}
		for station in 2..count {
			let mut next = vec![f32::INFINITY; LANES * LANES];
			for i in 0..LANES {
				for j in 0..LANES {
					for k in 0..LANES {
						if station == count - 1 && k != 3 {
							continue;
						}
						let previous = candidates[station - 2][i];
						let current = candidates[station - 1][j];
						let point = candidates[station][k];
						let bend = (point - 2.0 * current + previous).dot(side);
						let lateral = (point - current).dot(side);
						let value = costs[i * LANES + j]
							+ local_cost(station, k)
							+ (0.9 * bend * bend + 0.45 * lateral * lateral) / station_length;
						if value < next[j * LANES + k] {
							next[j * LANES + k] = value;
							parents[station][j * LANES + k] = i;
						}
					}
				}
			}
			costs = next;
		}
		let mut lanes = vec![3usize; count];
		lanes[count - 2] = (0..LANES)
			.min_by(|&a, &b| costs[a * LANES + 3].total_cmp(&costs[b * LANES + 3]))
			.unwrap_or(3);
		for station in (2..count).rev() {
			lanes[station - 2] = parents[station][lanes[station - 1] * LANES + lanes[station]];
		}
		let mut path: Vec<_> = (0..count).map(|i| candidates[i][lanes[i]]).collect();
		path[0] = a;
		path[count - 1] = b;
		// Corner cutting stays inside the candidate convex hull and preserves
		// exact graph junctions, unlike overshooting spline interpolation.
		for _ in 0..1 {
			if path.len() * 2 > budget {
				break;
			}
			let mut smooth = Vec::with_capacity(path.len() * 2);
			smooth.push(a);
			for segment in path.windows(2) {
				smooth.push(segment[0] * 0.75 + segment[1] * 0.25);
				smooth.push(segment[0] * 0.25 + segment[1] * 0.75);
			}
			smooth.push(b);
			path = smooth;
		}
		path
	}
}

/// The channel is fitted inside the locally surveyed, already graded valley.
/// No lateral survey samples the fine terrain or requests another allocation.
pub struct ChannelRoute {
	pub path: Vec<Vec2>,
	pub distances: Vec<f32>,
	pub bends: Vec<ChannelBend>,
}

impl ChannelRoute {
	pub fn build(
		valley: &ValleyRoute,
		bounds: Bounds2,
		half_width: f32,
		reserve: f32,
		key: u64,
		budget: usize,
		field: impl Fn(Vec2) -> f32,
	) -> Self {
		let budget = budget.clamp(2, 192);
		let length = valley.length();
		let clearance = half_width + 20.0;
		let buffer = (half_width * 4.0 + 100.0).min(length * 0.2);
		let usable = (length - 2.0 * buffer).max(0.0);
		let count = ((usable / (half_width * 16.0).clamp(650.0, 2400.0)).round() as usize)
			.min(12)
			.min(budget.saturating_sub(valley.path.len()) / 5);
		let random = |i: usize| {
			let mut x = key.wrapping_add((i as u64 + 1).wrapping_mul(0x9E3779B97F4A7C15));
			x = (x ^ (x >> 30)).wrapping_mul(0xBF58476D1CE4E5B9);
			x = (x ^ (x >> 27)).wrapping_mul(0x94D049BB133111EB);
			((x ^ (x >> 31)) >> 40) as f32 / 16_777_215.0
		};
		let weights: Vec<_> = (0..count).map(|i| 0.75 + 0.5 * random(i * 3)).collect();
		let total: f32 = weights.iter().sum();
		let mut start = buffer;
		let mut bends = Vec::new();
		for (i, &weight) in weights.iter().enumerate() {
			let end = start + usable * weight / total.max(0.001);
			let gradient = ((valley.sample(&valley.levels, start)
				- valley.sample(&valley.levels, end))
				/ (end - start).max(1.0))
			.max(0.0);
			let mobility = (1.0 - gradient / 0.035).clamp(0.0, 1.0);
			let max_distance = (half_width * 5.0).min((end - start) * 0.36);
			let mut available = [clearance; 2];
			// Three longitudinal sections prevent an apex-only survey from
			// fitting a bend through an intervening ridge. At most 36 queries/proposal,
			// including two bracket refinements per side/section.
			for side_index in 0..2 {
				let sign = if side_index == 0 { 1.0 } else { -1.0 };
				let mut bank = max_distance;
				for fraction in [0.25, 0.5, 0.75] {
					let d = start + (end - start) * fraction;
					let (p, tangent) = valley.frame(d);
					let normal = Vec2::new(-tangent.y, tangent.x) * sign;
					let center = field(p);
					if !center.is_finite() {
						bank = 0.0;
						continue;
					}
					let fits = |offset: f32| {
						let q = p + normal * offset;
						let h = field(q);
						h.is_finite()
							&& h - center <= (6.0 + half_width * 0.08).min(20.0)
							&& bounds.contains(q - Vec2::splat(reserve + half_width))
							&& bounds.contains(q + Vec2::splat(reserve + half_width))
					};
					let mut local = 0.0;
					for fraction in [0.33333334, 0.6666667, 1.0] {
						let offset = max_distance * fraction;
						if fits(offset) {
							local = offset;
						} else {
							let mut blocked = offset;
							for _ in 0..2 {
								let middle = (local + blocked) * 0.5;
								if fits(middle) {
									local = middle;
								} else {
									blocked = middle;
								}
							}
							break;
						}
					}
					bank = bank.min(local);
				}
				available[side_index] = bank;
			}
			let sign = if (i + (key & 1) as usize) % 2 == 0 { 1.0 } else { -1.0 };
			let bank = if sign > 0.0 { available[0] } else { available[1] };
			let amplitude =
				(bank - clearance).max(0.0) * mobility * (0.78 + 0.2 * random(i * 3 + 1));
			if amplitude > half_width * 0.15 {
				bends.push(ChannelBend {
					start,
					end,
					amplitude: amplitude * sign,
					skew: (random(i * 3 + 2) - 0.5) * 0.36,
					available_left: available[0],
					available_right: available[1],
					bank_clearance: clearance,
					gradient,
				});
			}
			start = end;
		}
		// Bound both tessellation and retry work. A folded offset is rejected,
		// never published merely because its surveyed banks were wide enough.
		for _ in 0..=12 {
			let route = Self::tessellate(valley, &bends, budget, half_width);
			if !Self::self_crosses(&route.path) {
				return route;
			}
			if bends.pop().is_none() {
				break;
			}
		}
		Self { path: valley.path.clone(), distances: valley.distances.clone(), bends: Vec::new() }
	}

	fn tessellate(
		valley: &ValleyRoute,
		bends: &[ChannelBend],
		budget: usize,
		half_width: f32,
	) -> Self {
		let at = |s: f32| {
			let (p, t) = valley.frame(s);
			let offset = bends
				.iter()
				.find(|b| s >= b.start && s <= b.end)
				.map(|b| b.offset(s))
				.unwrap_or(0.0);
			p + Vec2::new(-t.y, t.x) * offset
		};
		let mut distances = valley.distances.clone();
		for b in bends {
			distances.extend([b.start, (b.start + b.end) * 0.5, b.end]);
		}
		distances.sort_by(f32::total_cmp);
		distances.dedup_by(|a, b| (*a - *b).abs() < 0.01);
		// Proposal count reserves five slots per bend, so mandatory knots fit.
		while distances.len() < budget {
			let best = distances
				.windows(2)
				.enumerate()
				.map(|(i, d)| {
					let a = at(d[0]);
					let b = at(d[1]);
					let error = [0.25, 0.5, 0.75]
						.into_iter()
						.map(|t| at(d[0] + (d[1] - d[0]) * t).distance(a.lerp(b, t)))
						.fold(0.0, f32::max);
					(i, error)
				})
				.max_by(|a, b| a.1.total_cmp(&b.1));
			let Some((i, error)) = best else {
				break;
			};
			if error < (half_width * 0.08).max(2.0) {
				break;
			}
			distances.insert(i + 1, (distances[i] + distances[i + 1]) * 0.5);
		}
		let mut path: Vec<_> = distances.iter().map(|&s| at(s)).collect();
		if let (Some(first), Some(last)) = (valley.path.first(), valley.path.last()) {
			path[0] = *first;
			let end = path.len() - 1;
			path[end] = *last;
		}
		Self { path, distances, bends: bends.to_vec() }
	}

	pub fn self_crosses(path: &[Vec2]) -> bool {
		for (i, a) in path.windows(2).enumerate() {
			for b in path.windows(2).skip(i + 2) {
				let u = a[1] - a[0];
				let v = b[1] - b[0];
				let cross = u.perp_dot(v);
				if cross.abs() < 0.001 {
					continue;
				}
				let t = (b[0] - a[0]).perp_dot(v) / cross;
				let s = (b[0] - a[0]).perp_dot(u) / cross;
				if t > 0.00001 && t < 0.99999 && s > 0.00001 && s < 0.99999 {
					return true;
				}
			}
		}
		false
	}
}
