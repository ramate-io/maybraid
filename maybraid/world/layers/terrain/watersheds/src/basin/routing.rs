//! Bounded valley selection followed by locally fitted channel bends.

#[cfg(test)]
mod tests;

use crate::basin::BasinPlanningConfig;
use bevy_math::Vec2;
use procedural_common::{Bounds2, Smoothstep01};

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
	pub entry_offset: f32,
	pub exit_offset: f32,
	pub entry_slope: f32,
	pub exit_slope: f32,
	/// Longitudinal excursion, used only by occasional spacious bends.
	pub loopback: f32,
}

impl ChannelBend {
	fn apex(&self) -> f32 {
		self.start + (self.end - self.start) * (0.5 + self.skew)
	}
	fn offset(&self, distance: f32) -> f32 {
		let apex = self.apex();
		let (start, end, a, b, ma, mb) = if distance <= apex {
			(self.start, apex, self.entry_offset, self.amplitude, self.entry_slope, 0.0)
		} else {
			(apex, self.end, self.amplitude, self.exit_offset, 0.0, self.exit_slope)
		};
		let span = (end - start).max(0.001);
		let t = ((distance - start) / span).clamp(0.0, 1.0);
		let t2 = t * t;
		let t3 = t2 * t;
		(2.0 * t3 - 3.0 * t2 + 1.0) * a
			+ (t3 - 2.0 * t2 + t) * span * ma
			+ (-2.0 * t3 + 3.0 * t2) * b
			+ (t3 - t2) * span * mb
	}
	fn along(&self, distance: f32) -> f32 {
		if self.loopback == 0.0 {
			return 0.0;
		}
		// Reverse on a flank where the lateral offset is changing quickly.
		// Reversing at the apex, where its derivative vanishes, creates a
		// cusp or a folded path. Keep the apex moving downstream at unit speed.
		let (a, b) =
			if self.skew >= 0.0 { (self.start, self.apex()) } else { (self.apex(), self.end) };
		if distance <= a || distance >= b {
			return 0.0;
		}
		let t = (distance - a) / (b - a);
		self.loopback * (std::f32::consts::TAU * t).sin() * (std::f32::consts::PI * t).sin().powi(2)
	}
	fn join(bends: &mut [Self]) {
		for b in bends.iter_mut() {
			b.entry_offset = 0.0;
			b.exit_offset = 0.0;
			b.entry_slope = 0.0;
			b.exit_slope = 0.0;
		}
		for i in 1..bends.len() {
			let (left, right) = bends.split_at_mut(i);
			let a = &mut left[i - 1];
			let b = &mut right[0];
			if (a.end - b.start).abs() > 0.01 {
				continue;
			}
			let lo = -(a.available_right - a.bank_clearance)
				.min(b.available_right - b.bank_clearance)
				.max(0.0);
			let hi = (a.available_left - a.bank_clearance)
				.min(b.available_left - b.bank_clearance)
				.max(0.0);
			let offset = ((a.amplitude + b.amplitude) * 0.5).clamp(lo, hi);
			let da = (offset - a.amplitude) / (a.end - a.apex()).max(0.001);
			let db = (b.amplitude - offset) / (b.apex() - b.start).max(0.001);
			// Shape-preserving shared derivative: no flattening at an
			// inflection, and no cubic overshoot beyond surveyed banks.
			let slope = if da * db > 0.0 { 2.0 * da * db / (da + db) } else { 0.0 };
			a.exit_offset = offset;
			b.entry_offset = offset;
			a.exit_slope = slope;
			b.entry_slope = slope;
		}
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
		// Subtracting a large plunge can round below the receiving lake
		// even at t = 1. Preserve every surveyed vertex and its level bounds.
		let (a, b) = (values[end - 1], values[end]);
		if t == 1.0 {
			b
		} else {
			(a + (b - a) * t).clamp(a.min(b), a.max(b))
		}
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
		let budget = config.survey_budget();
		let count = ((a.distance(b) / 1800.0).ceil() as usize + 1)
			.clamp(2, 17)
			.min((budget / 2).max(2));
		let axis = b - a;
		let side = Vec2::new(-axis.y, axis.x).normalize_or_zero();
		// Penalize bend angles and extra length, not raw world-space offsets.
		// Otherwise broad turns become prohibitively expensive on long reaches.
		let station_length = (axis.length() / (count - 1) as f32).max(1.0);
		let margin = config.route_margin();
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
		const BANK_MARGIN_M: f32 = 20.0;
		const ROCK_RISE_M: std::ops::Range<f32> = 20.0..80.0;
		// Meet the fixed node on the valley tangent, with only a short
		// straight collar for the join. The Hermite offset also has zero
		// derivative at the first and last bend.
		const JOIN_RADII: f32 = 0.75;
		const MAX_JOIN_SHARE: f32 = 0.1;
		let buffer = (half_width * JOIN_RADII).min(length * MAX_JOIN_SHARE);
		let usable = (length - 2.0 * buffer).max(0.0);
		let count = ((usable / (half_width * 12.0).clamp(500.0, 2100.0)).round() as usize)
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
		let mut loop_checks = Vec::new();
		for (i, &weight) in weights.iter().enumerate() {
			let end = start + usable * weight / total.max(0.001);
			let gradient = ((valley.sample(&valley.levels, start)
				- valley.sample(&valley.levels, end))
				/ (end - start).max(1.0))
			.max(0.0);
			let mobility = (1.0 - gradient / 0.035).clamp(0.0, 1.0);
			let strong = random(i * 7 + 101) > 0.78;
			let skew = (random(i * 3 + 2) - 0.5) * 0.30;
			let proposed_loop = (end - start) * (0.5 + skew.abs()) * 0.235;
			const MIN_SURVEY_M: f32 = 105.0;
			let max_distance = (half_width * 6.0).max(MIN_SURVEY_M).min((end - start) * 0.65);
			let mut available = [max_distance; 2];
			let mut exposure = [0.0f32; 2];
			let mut floors = [0.0; 3];
			// Share the center/frame between both banks. Three sections, each
			// one center plus at most five probes per bank: <=33 queries.
			for (section, fraction) in [0.25, 0.5, 0.75].into_iter().enumerate() {
				let d = start + (end - start) * fraction;
				let (p, tangent) = valley.frame(d);
				let center = field(p);
				floors[section] = center;
				if !center.is_finite() {
					available = [0.0; 2];
					break;
				}
				for side_index in 0..2 {
					let sign = if side_index == 0 { 1.0 } else { -1.0 };
					let normal = Vec2::new(-tangent.y, tangent.x) * sign;
					let mut rock = 0.0_f32;
					let mut fits = |offset: f32| {
						let q = p + normal * offset;
						let h = field(q);
						// Only real terrain can take the place of a bank.
						// Infinity marks a protected lake, not a rock face.
						if h.is_finite() {
							let rise = h - center;
							rock = rock.max(Smoothstep01::eval(
								(rise - ROCK_RISE_M.start) / (ROCK_RISE_M.end - ROCK_RISE_M.start),
							));
						}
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
					// The narrowest surveyed section limits the bend. A
					// distant cliff cannot waive a nearer floodplain's setback.
					if local < available[side_index] {
						available[side_index] = local;
						exposure[side_index] = rock;
					} else if local == available[side_index] {
						exposure[side_index] = exposure[side_index].min(rock);
					}
				}
			}
			let sign = if (i + (key & 1) as usize) % 2 == 0 { 1.0 } else { -1.0 };
			let margin = BANK_MARGIN_M.min(half_width * 0.4);
			let clearance_at = |side: usize| half_width + margin * (1.0 - exposure[side]);
			let preferred = usize::from(sign < 0.0);
			let other = 1 - preferred;
			let side = if available[preferred] <= clearance_at(preferred)
				&& available[other] > clearance_at(other)
			{
				other
			} else {
				preferred
			};
			let sign = if side == preferred { sign } else { -sign };
			let bank = available[side];
			let clearance = clearance_at(side);
			// Shared group strength creates quiet/active runs instead of an
			// identically energetic wave at every station.
			let activity = if random((i / 3) * 11 + 300) < 0.28 {
				0.35
			} else if strong {
				0.98
			} else {
				0.72 + 0.2 * random(i * 3 + 1)
			};
			let amplitude = (bank - clearance).max(0.0) * mobility * activity;
			let loopback = if strong && amplitude > half_width * 2.5 && mobility > 0.8 {
				proposed_loop
			} else {
				0.0
			};
			if amplitude > half_width * 0.15 {
				if loopback > 0.0 {
					loop_checks.push((bends.len(), floors));
				}
				bends.push(ChannelBend {
					start,
					end,
					amplitude: amplitude * sign,
					skew,
					available_left: available[0],
					available_right: available[1],
					bank_clearance: clearance,
					gradient,
					entry_offset: 0.0,
					exit_offset: 0.0,
					entry_slope: 0.0,
					exit_slope: 0.0,
					loopback,
				});
			}
			start = end;
		}
		ChannelBend::join(&mut bends);
		// A loop also moves longitudinally. Verify its three shifted sections,
		// reusing the surveyed center heights; at most three extra probes.
		for (index, floors) in loop_checks {
			let bend = &mut bends[index];
			for (section, fraction) in [0.25, 0.5, 0.75].into_iter().enumerate() {
				let d = bend.start + (bend.end - bend.start) * fraction;
				let (p, t) = valley.frame(d + bend.along(d));
				let q = p + Vec2::new(-t.y, t.x) * bend.offset(d);
				let h = field(q);
				if !h.is_finite() || h - floors[section] > (6.0 + half_width * 0.08).min(20.0) {
					bend.loopback = 0.0;
					break;
				}
			}
		}

		// Bound both tessellation and retry work. A folded offset is rejected,
		// never published merely because its surveyed banks were wide enough.
		for _ in 0..=12 {
			ChannelBend::join(&mut bends);
			let route = Self::tessellate(valley, &bends, budget, half_width);
			if !Self::self_crosses(&route.path)
				&& route.path.iter().all(|&p| {
					bounds.contains(p - Vec2::splat(reserve + half_width))
						&& bounds.contains(p + Vec2::splat(reserve + half_width))
				}) {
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
			let bend = bends.iter().find(|b| s >= b.start && s <= b.end);
			let offset = bend.map(|b| b.offset(s)).unwrap_or(0.0);
			let along = bend.map(|b| b.along(s)).unwrap_or(0.0);
			let (p, t) = valley.frame(s + along);
			p + Vec2::new(-t.y, t.x) * offset
		};
		let mut distances = valley.distances.clone();
		for b in bends {
			distances.extend([b.start, b.apex(), b.end]);
		}
		distances.sort_by(f32::total_cmp);
		distances.dedup_by(|a, b| (*a - *b).abs() < 0.01);
		let points: Vec<_> = distances.iter().map(|&s| at(s)).collect();
		let mut intervals = std::collections::BinaryHeap::new();
		for (i, pair) in distances.windows(2).enumerate() {
			intervals.push(CurveInterval::new(pair[0], pair[1], points[i], points[i + 1], &at));
		}
		// Evaluate each new interval once. A heap selects the worst cached
		// error, avoiding a full resurvey of all segments after every split.
		let mut vertices = distances.len();
		while vertices < budget {
			let Some(interval) = intervals.pop() else {
				break;
			};
			if interval.error < (half_width * 0.06).max(1.5) {
				intervals.push(interval);
				break;
			}
			let middle = (interval.start + interval.end) * 0.5;
			intervals.push(CurveInterval::new(
				interval.start,
				middle,
				interval.a,
				interval.middle,
				&at,
			));
			intervals.push(CurveInterval::new(
				middle,
				interval.end,
				interval.middle,
				interval.b,
				&at,
			));
			vertices += 1;
		}
		let mut knots: Vec<_> = intervals.into_iter().map(|i| (i.start, i.a)).collect();
		if let (Some(&s), Some(&p)) = (distances.last(), points.last()) {
			knots.push((s, p));
		}
		knots.sort_by(|a, b| a.0.total_cmp(&b.0));
		let (distances, mut path): (Vec<_>, Vec<_>) = knots.into_iter().unzip();
		if let (Some(first), Some(last)) = (valley.path.first(), valley.path.last()) {
			path[0] = *first;
			let end = path.len() - 1;
			path[end] = *last;
		}
		Self { path, distances, bends: bends.to_vec() }
	}

	/// Longest straight runs first, so a limited vertex budget goes where
	/// the channel has the least existing curvature.
	fn straight_runs(&self) -> Vec<(usize, usize, f32)> {
		const MIN_CHORD_M: f32 = 420.0;
		// Grade samples can split a single straight into many short
		// segments. Group by direction, keeping every station for grading.
		// A few degrees of heading change can still read as one long
		// straight. Group shallow turns up to about eight degrees.
		const MAX_TURN_SINE: f32 = 0.14;
		let mut spans = Vec::new();
		let mut i = 0;
		while i + 1 < self.path.len() {
			let axis = (self.path[i + 1] - self.path[i]).normalize_or_zero();
			let mut end = i + 1;
			while end + 1 < self.path.len() {
				let next = self.path[end + 1] - self.path[end];
				if next.dot(axis) <= 0.0
					|| next.perp_dot(axis).abs() > MAX_TURN_SINE * next.length()
				{
					break;
				}
				end += 1;
			}
			let length = self.path[i].distance(self.path[end]);
			if length >= MIN_CHORD_M {
				spans.push((i, end, length));
			}
			i = end;
		}
		spans.sort_by(|a, b| b.2.total_cmp(&a.2));
		spans
	}

	/// Fit smaller bows into long chords left between the primary bends.
	/// Preserve the valley station of each offset for the subsequent grade
	/// solve. No extra work on already well resolved sections.
	pub(super) fn follow_banks(
		&self,
		valley: &ValleyRoute,
		radius: f32,
		key: u64,
		budget: usize,
		field: impl Fn(Vec2) -> f32,
	) -> Option<Self> {
		const KNOT_GAP_M: f32 = 5.0;
		const MAX_BOW_M: f32 = 950.0;
		const SHOULDERS_AND_PEAK: [f32; 3] = [0.25, 0.5, 0.75];
		const MAX_GRADE: f32 = 0.045;
		const MAX_RISE_M: f32 = 8.0;
		const MAX_AMPLITUDE_SHARE: f32 = 0.14;
		const MAX_AMPLITUDE_RADII: f32 = 2.2;
		const BOW_SALT: u32 = 0x6ba3;
		let seed = procedural_common::SeededHash::new((key ^ (key >> 32)) as u32 ^ BOW_SALT);
		let mut room = budget.saturating_sub(self.path.len());
		let mut path = self.path.clone();
		let mut additions = Vec::new();
		let mut changed = false;
		for (i, end, length) in self.straight_runs() {
			let start = self.distances[i];
			let extent = self.distances[end] - start;
			let grade = (valley.sample(&valley.levels, start)
				- valley.sample(&valley.levels, self.distances[end]))
			.abs() / length;
			let mobility = 1.0 - Smoothstep01::eval(grade / MAX_GRADE);
			if mobility <= 0.0 || extent <= 0.0 {
				continue;
			}
			let a = self.path[i];
			let b = self.path[end];
			let normal = (b - a).normalize().perp();
			let count = (length / MAX_BOW_M).ceil() as usize;
			// A bow needs three stations, including any it can reuse.
			if room + (end - i - 1) < SHOULDERS_AND_PEAK.len() {
				continue;
			}
			// New and existing stations must use the same baseline. A
			// straight chord through a shallow turn can miss an existing
			// vertex by tens of metres and introduce a sharp kink.
			let point_at = |s: f32| {
				let k = self.distances.partition_point(|&d| d < s).clamp(i + 1, end);
				let t = (s - self.distances[k - 1]) / (self.distances[k] - self.distances[k - 1]);
				self.path[k - 1].lerp(self.path[k], t)
			};
			let span = length / count as f32;
			for j in 0..count {
				let at = |t: f32| (j as f32 + t) / count as f32;
				let center = point_at(start + extent * at(0.5));
				let floor = field(center);
				if !floor.is_finite() {
					continue;
				}
				let phase = seed.unit_i32(i as i32, j as i32);
				let sign = if (i + j + key as usize) % 2 == 0 { 1.0 } else { -1.0 };
				let amplitude = (span * MAX_AMPLITUDE_SHARE).min(radius * MAX_AMPLITUDE_RADII)
					* mobility * (0.45 + 0.55 * phase);
				let skew = (phase - 0.5) * 0.24;
				let offset = |f: f32| {
					let wave = (std::f32::consts::PI * f).sin();
					amplitude * wave * wave * (1.0 + skew * (f - 0.5) * 4.0)
				};
				// Move interior samples laterally at their original valley
				// stations. Add only the missing shoulders and apex.
				let first =
					self.distances.partition_point(|&s| s <= start + extent * at(0.0)).max(i + 1);
				let last =
					self.distances.partition_point(|&s| s < start + extent * at(1.0)).min(end);
				let mut knots = Vec::with_capacity(SHOULDERS_AND_PEAK.len());
				for f in SHOULDERS_AND_PEAK {
					let t = at(f);
					let s = start + extent * t;
					if self.distances[i..=end].iter().all(|d| (s - d).abs() > KNOT_GAP_M) {
						knots.push((s, point_at(s), offset(f)));
					}
				}
				if knots.len() > room {
					continue;
				}
				let move_knot = |k: usize, side: f32| {
					let f = (self.distances[k] - start) / extent * count as f32 - j as f32;
					self.path[k] + normal * (side * offset(f))
				};
				// Reject the whole excursion if a shoulder enters a lake
				// or a bank crosses a wall. Try the other side once.
				for side in [sign, -sign] {
					let bank = center + normal * (side * (amplitude + radius));
					if field(bank) > floor + MAX_RISE_M
						|| knots
							.iter()
							.any(|&(_, p, h)| !field(p + normal * (side * h)).is_finite())
						|| (first..last).any(|k| !field(move_knot(k, side)).is_finite())
					{
						continue;
					}
					for k in first..last {
						path[k] = move_knot(k, side);
					}
					room -= knots.len();
					additions.extend(knots.iter().map(|&(s, p, h)| (s, p + normal * (side * h))));
					changed = true;
					break;
				}
			}
		}
		if !changed {
			return None;
		}
		additions.extend(self.distances.iter().copied().zip(path));
		additions.sort_by(|a, b| a.0.total_cmp(&b.0));
		let (distances, path) = additions.into_iter().unzip();
		Some(Self { path, distances, bends: self.bends.clone() })
	}

	/// Downscale unresolved straights into a chain of wet-channel stations.
	/// A bank may already touch rock, so survey room for the flowing core
	/// here instead of requiring another full flood channel beside it.
	pub(super) fn local_channel(
		&self,
		valley: &ValleyRoute,
		radius: f32,
		key: u64,
		budget: usize,
		field: impl Fn(Vec2) -> f32,
	) -> Option<Self> {
		const MIN_RADIUS_M: f32 = 22.0;
		const MAX_GRADE: f32 = 0.025;
		const KNOT_RADII: f32 = 1.8;
		const MIN_KNOT_M: f32 = 60.0;
		const MIN_STEPS: usize = 5;
		const BEND_RADII: f32 = 12.0;
		const MAX_SHIFT_RADII: f32 = 1.35;
		const MAX_SHIFT_SHARE: f32 = 0.125;
		const CORE_RADII: f32 = 0.30;
		const RISE_M: f32 = 8.0;
		const SALT: u32 = 0x42cb_1899;
		if radius < MIN_RADIUS_M || self.path.len() >= budget {
			return None;
		}
		let hash = procedural_common::SeededHash::new((key ^ (key >> 32)) as u32 ^ SALT);
		let mut room = budget - self.path.len();
		let mut replacements = Vec::new();
		for (i, end, length) in self.straight_runs() {
			let start = self.distances[i];
			let extent = self.distances[end] - start;
			let drop = valley.sample(&valley.levels, start)
				- valley.sample(&valley.levels, start + extent);
			let mobility = 1.0 - Smoothstep01::eval(drop.abs() / (length * MAX_GRADE));
			let spacing = (radius * KNOT_RADII).max(MIN_KNOT_M);
			let steps = (length / spacing).ceil() as usize;
			if mobility <= 0.0
				|| extent <= 0.0
				|| steps < MIN_STEPS
				|| steps <= end - i
				|| steps > room + (end - i)
			{
				continue;
			}
			let normal = (self.path[end] - self.path[i]).normalize().perp();
			let seed = |j| hash.unit_i32(i as i32, j);
			let lobes = (length / (radius * BEND_RADII) + seed(0)).floor().max(1.0);
			let amplitude =
				(length / lobes * MAX_SHIFT_SHARE).min(radius * MAX_SHIFT_RADII) * mobility;
			// Warp the phase to vary bend lengths. Replace straight interior
			// controls only, preserving both end stations and their order.
			let mut children = Vec::with_capacity(steps - 1);
			for j in 1..steps {
				let t = j as f32 / steps as f32;
				let s = start + extent * t;
				let k = self.distances.partition_point(|&d| d < s).clamp(i + 1, end);
				let f = (s - self.distances[k - 1]) / (self.distances[k] - self.distances[k - 1]);
				let p = self.path[k - 1].lerp(self.path[k], f);
				let phase = t * lobes + (seed(1) - 0.5) * t * (1.0 - t);
				let wave = (std::f32::consts::PI * phase).sin();
				let shift = amplitude * wave * (0.65 + 0.35 * seed(2 + phase.floor() as i32));
				children.push((s, p, shift, field(p)));
			}
			// Try both orientations, then a tighter bend in confined terrain.
			let sign = if seed(-1) < 0.5 { -1.0 } else { 1.0 };
			for gain in [sign, -sign, sign * 0.5, -sign * 0.5] {
				let clear = children.iter().all(|&(s, p, offset, floor)| {
					let shift = offset * gain;
					let core = shift + shift.signum() * radius * CORE_RADII;
					// A wall can contain a river. A low hollow cannot support one.
					let bed = field(p + normal * shift);
					floor.is_finite()
						&& bed.is_finite() && bed >= valley.sample(&valley.levels, s)
						&& field(p + normal * core) <= floor + RISE_M
				});
				if clear {
					let chain: Vec<_> =
						children.iter().map(|&(s, p, h, _)| (s, p + normal * (gain * h))).collect();
					replacements.push((i, end, chain));
					room -= steps - (end - i);
					break;
				}
			}
		}
		if replacements.is_empty() {
			return None;
		}
		// Longest-first selection, then a single pass in downstream order.
		replacements.sort_by_key(|(i, _, _)| *i);
		let parent =
			|range: std::ops::Range<usize>| range.map(|k| (self.distances[k], self.path[k]));
		let mut stations = Vec::with_capacity(budget - room);
		let mut next = 0;
		for (i, end, chain) in replacements {
			stations.extend(parent(next..i + 1));
			stations.extend(chain);
			next = end;
		}
		stations.extend(parent(next..self.path.len()));
		let (distances, path) = stations.into_iter().unzip();
		Some(Self { path, distances, bends: self.bends.clone() })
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

struct CurveInterval {
	start: f32,
	end: f32,
	a: Vec2,
	b: Vec2,
	middle: Vec2,
	error: f32,
}
impl CurveInterval {
	fn new(start: f32, end: f32, a: Vec2, b: Vec2, at: &impl Fn(f32) -> Vec2) -> Self {
		let middle = at((start + end) * 0.5);
		let error = middle
			.distance(a.lerp(b, 0.5))
			.max(at(start + (end - start) * 0.25).distance(a.lerp(b, 0.25)))
			.max(at(start + (end - start) * 0.75).distance(a.lerp(b, 0.75)));
		Self { start, end, a, b, middle, error }
	}
}
impl PartialEq for CurveInterval {
	fn eq(&self, other: &Self) -> bool {
		self.error == other.error && self.start == other.start
	}
}
impl Eq for CurveInterval {}
impl PartialOrd for CurveInterval {
	fn partial_cmp(&self, other: &Self) -> Option<std::cmp::Ordering> {
		Some(self.cmp(other))
	}
}
impl Ord for CurveInterval {
	fn cmp(&self, other: &Self) -> std::cmp::Ordering {
		self.error
			.total_cmp(&other.error)
			.then_with(|| self.start.total_cmp(&other.start))
	}
}
