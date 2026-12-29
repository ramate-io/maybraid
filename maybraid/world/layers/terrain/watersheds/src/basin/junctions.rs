//! Resolve connecting valleys before fitting the individual channels.
use crate::basin::{
	routing::{ChannelRoute, ValleyRoute},
	BasinLakeGrade, BasinPlan, BasinPlanningConfig, BasinPoint, BasinPointKey, BasinReach,
};
use bevy_math::Vec2;
use std::collections::BTreeMap;

// Probe between coarse route vertices without requesting fine terrain.
pub(super) const SUPPORT_SPACING_M: f32 = 100.0;

impl BasinPlan {
	/// Compare cuts across the divide, repeated climbs and conflicts with
	/// downstream valleys. Only earlier sinks are eligible, keeping the DAG.
	pub(super) fn outlet_cost(
		source: &BasinPoint,
		target: &BasinPoint,
		accepted: &[(&BasinPoint, &BasinPoint)],
		height: &impl Fn(Vec2) -> f32,
	) -> f32 {
		let axis = target.position - source.position;
		let length = axis.length();
		let mut previous = source.surface + 6.0;
		let mut climb = 0.0;
		let mut ridge: f32 = 0.0;
		for k in 1..=5 {
			let t = k as f32 / 6.0;
			let h = height(source.position + axis * t);
			if !h.is_finite() {
				return f32::INFINITY;
			}
			let grade = source.surface + (target.surface - source.surface) * t;
			ridge = ridge.max(h - grade);
			climb += (h - previous).max(0.0);
			previous = h;
		}
		let mut cost = length + ridge * 18.0 + climb * 4.0;
		for (a, b) in accepted {
			let downstream = b.position - a.position;
			if a.key == target.key {
				// A reversal at the confluence costs roughly a quarter of a
				// normal sink spacing. Allow one if the alternatives cross a ridge.
				let dot = axis.normalize_or_zero().dot(downstream.normalize_or_zero());
				cost += (0.4 - dot).max(0.0) * 2200.0;
			} else if b.key != target.key {
				let d = a.position - source.position;
				// A long diagonal that passes through an intermediate
				// catchment can repeatedly cross its winding trunk even if
				// the straight chords never meet. Charge for the bypass.
				let t = d.dot(axis) / axis.length_squared().max(1.0);
				if (0.08..0.92).contains(&t) {
					let separation = (d - axis * t).length();
					cost += (2200.0 - separation).max(0.0) * 9.0;
				}
				let det = axis.perp_dot(downstream);
				if det.abs() > 0.001
					&& (0.0..1.0).contains(&(d.perp_dot(downstream) / det))
					&& (0.0..1.0).contains(&(d.perp_dot(axis) / det))
				{
					cost += 16000.0;
				}
			}
		}
		cost
	}

	pub(super) fn align_junctions(
		&mut self,
		config: &BasinPlanningConfig,
		lake: Option<&BasinLakeGrade>,
		group: u64,
		water: f32,
		height: &impl Fn(Vec2) -> f32,
	) {
		let outlets: BTreeMap<BasinPointKey, _> = self
			.reaches
			.iter()
			.map(|r| (r.from, (r.path[1] - r.path[0]).normalize_or_zero()))
			.collect();
		let groups: BTreeMap<_, _> = self.points.iter().map(|p| (p.key, p.lake_group)).collect();
		let grade = lake.map(|g| g.modulation(&self.points));
		let bed = |p: Vec2| {
			grade
				.as_ref()
				.map_or_else(|| height(p), |g| g.modify_elevation(height(p), p.x, p.y))
		};
		let margin = Vec2::splat(config.route_margin());
		let budget = config.survey_budget();
		for reach in &mut self.reaches {
			if groups[&reach.from].is_some() || reach.path.len() + 3 > budget {
				continue;
			}
			let mut path = reach.path.clone();
			if groups[&reach.to] == Some(group) {
				if path.len() + 5 > budget {
					continue;
				}
				Self::fit_inlet(&mut path, water, &bed);
			} else if let Some(&out) = outlets.get(&reach.to) {
				Self::turn_into(&mut path, out);
			} else {
				continue;
			}
			if path.len() <= budget
				&& path
					.iter()
					.all(|&p| self.bounds.contains(p - margin) && self.bounds.contains(p + margin))
				&& path.windows(2).all(|p| p[0].distance_squared(p[1]) > 1.0)
				&& !ChannelRoute::self_crosses(&path)
			{
				reach.path = path;
			}
		}
	}

	/// Keep a distinct tributary angle but turn into the receiving flow over
	/// the last few hundred metres. Do not bend back along a near-opposing leg.
	fn turn_into(path: &mut Vec<Vec2>, out: Vec2) {
		let n = path.len();
		let end = path[n - 1];
		let leg = end - path[n - 2];
		let incoming = leg.normalize_or_zero();
		let cosine = incoming.dot(out);
		if !(-0.88..0.92).contains(&cosine) || leg.length() < 80.0 {
			return;
		}
		let angle = incoming.perp_dot(out).atan2(cosine);
		let tangent = Vec2::from_angle((angle * 0.62).clamp(-1.22, 1.22)).rotate(incoming);
		let span = leg.length().min(900.0);
		// Keep the upstream samples exactly on the original straight segment.
		let start = end - incoming * span;
		path.pop();
		if leg.length() > span + 1.0 {
			path.push(start);
		}
		for t in [0.4, 0.8] {
			path.push(start.lerp(end, t) + (incoming - tangent) * span * t * t * (1.0 - t));
		}
		path.push(end);
	}

	/// Locate the first dry-to-wet crossing on the terrain-contour shore.
	/// Search across it for a lower sill at the same upstream distance, then
	/// ease back into the protected submerged connection.
	fn fit_inlet(path: &mut Vec<Vec2>, water: f32, bed: &impl Fn(Vec2) -> f32) {
		let mut was_dry = bed(path[0]) >= water;
		for i in 1..path.len() {
			let a = path[i - 1];
			let b = path[i];
			let dry = bed(b) >= water;
			if was_dry && !dry {
				let span = a.distance(b);
				if span < 200.0 {
					return;
				}
				let mut lo = 0.0;
				let mut hi = 1.0;
				for _ in 0..6 {
					let mid = (lo + hi) * 0.5;
					if bed(a.lerp(b, mid)) >= water {
						lo = mid;
					} else {
						hi = mid;
					}
				}
				let t = hi.clamp(0.2, 0.8);
				let shore = a.lerp(b, t);
				let tangent = (b - a) / span;
				let side = Vec2::new(-tangent.y, tangent.x);
				let width = (span * t.min(1.0 - t) * 0.55).min(450.0);
				let mut best = 0.0;
				let mut cost = bed(shore);
				for f in [-1.0, -0.5, 0.5, 1.0] {
					let d = width * f;
					let h = bed(shore + side * d) + d.abs() * 0.06;
					if h < cost {
						best = d;
						cost = h;
					}
				}
				if best.abs() > 1.0 {
					// Sample cubic smoothstep on either side of the sill so the
					// offset has zero slope at both anchors and at its peak.
					let delta = side * best;
					path.splice(
						i..i,
						[
							a.lerp(shore, 1.0 / 3.0) + delta * (7.0 / 27.0),
							a.lerp(shore, 2.0 / 3.0) + delta * (20.0 / 27.0),
							shore + delta,
							shore.lerp(b, 1.0 / 3.0) + delta * (20.0 / 27.0),
							shore.lerp(b, 2.0 / 3.0) + delta * (7.0 / 27.0),
						],
					);
				}
				return;
			}
			was_dry = dry;
		}
	}
}

/// Distances along the valley at each valley and channel vertex. A bend can
/// double back in XZ while both of these parameters stay monotone.
pub(super) struct ValleyProjection {
	pub valley: Vec<f32>,
	pub channel: Vec<f32>,
}

impl BasinPlan {
	/// Carry the lowest support along each route downstream before enforcing
	/// the grade back upstream. Otherwise a high junction lifts an entire
	/// tributary over a depression. Every incoming route constrains the same
	/// point, independent of discharge or which branch was encountered first.
	pub(super) fn fit_drainage(
		&mut self,
		order: &[usize],
		index: &BTreeMap<BasinPointKey, usize>,
		grade: f32,
		height: &impl Fn(Vec2) -> f32,
	) {
		for &i in order {
			let key = self.points[i].key;
			for r in self.reaches.iter().filter(|r| r.from == key) {
				let j = index[&r.to];
				let target = &self.points[j];
				// Surveyed lake surfaces and the receiving sea of island
				// streams are boundary conditions, not movable confluences.
				if target.lake_group.is_some() || self.candidate_outlets.contains(&target.key) {
					continue;
				}
				let mut limit = self.points[i].surface;
				for segment in r.path.windows(2) {
					let (a, b) = (segment[0], segment[1]);
					let length = a.distance(b);
					let steps = (length / SUPPORT_SPACING_M).ceil().max(1.0) as usize;
					let drop = grade * length / steps as f32;
					for k in 1..=steps {
						let p = a.lerp(b, k as f32 / steps as f32);
						limit = (limit - drop).min(height(p));
					}
				}
				self.points[j].surface = target.surface.min(limit);
			}
		}
	}

	/// Visit larger rivers first so each tributary sees the final floodplain
	/// of its main stem. A downstream reach has at least the combined area
	/// of its inlets. At equal discharge the lower incoming valley controls
	/// the junction. A key alone could force a high branch across that cut.
	pub(super) fn finish_profiles(
		&mut self,
		index: &BTreeMap<BasinPointKey, usize>,
		projections: &BTreeMap<u64, ValleyProjection>,
		min_grade: f32,
		height: &impl Fn(Vec2) -> f32,
	) {
		let mut order: Vec<_> = (0..self.reaches.len()).collect();
		order.sort_by(|&a, &b| {
			let (a, b) = (&self.reaches[a], &self.reaches[b]);
			b.contributing_area
				.total_cmp(&a.contributing_area)
				.then_with(|| {
					self.points[index[&a.from]]
						.surface
						.total_cmp(&self.points[index[&b.from]].surface)
				})
				.then(a.key.cmp(&b.key))
		});
		let mut incoming = BTreeMap::new();
		let mut outgoing = BTreeMap::<_, usize>::new();
		for i in order {
			let r = &self.reaches[i];
			let main = &self.reaches[*incoming.entry(r.to).or_insert(i)];
			let from = &self.points[index[&r.from]];
			let to = &self.points[index[&r.to]];
			outgoing.insert(r.from, i);
			// Lake mouths already have their own flat, clipped intervals.
			if from.lake_group.is_none() && to.lake_group.is_none() {
				let upstream = (main.key != r.key).then(|| main.valley_support());
				let downstream = outgoing.get(&r.to).map(|&j| self.reaches[j].valley_support());
				let floor = |p: Vec2, h| {
					let cut = upstream.as_ref().map_or(h, |g| g.modify_elevation(h, p.x, p.y));
					downstream.as_ref().map_or(cut, |out| out.modify_elevation(cut, p.x, p.y))
				};
				let r = &mut self.reaches[i];
				if upstream.is_some() || downstream.is_some() {
					r.fit_to_valley(from, to, min_grade, floor);
				}
				r.fit_support(&|p| floor(p, height(p)), min_grade);
			}
			let r = &mut self.reaches[i];
			if let Some(projection) = projections.get(&r.key) {
				for (h, &s) in r.valley_levels.iter_mut().zip(&projection.valley) {
					*h = ValleyRoute::sample_values(&projection.channel, &r.levels, s);
				}
				// An interpolated terminal plunge can lose a low bit crossing zero.
				r.valley_levels[0] = from.surface;
				let last = r.valley_levels.len() - 1;
				r.valley_levels[last] = to.surface;
				// A coarse valley chord can start descending well before
				// the actual waterfall lip. Keep the lip in the valley too,
				// without flattening the drop in the hydraulic profile.
				if from.lake_group.is_none() && to.lake_group.is_none() {
					r.retain_lips(projection, height);
				}
			} else {
				r.valley_levels.clone_from(&r.levels);
			}
		}
	}
}

impl BasinReach {
	fn retain_lips(&mut self, projection: &ValleyProjection, height: &impl Fn(Vec2) -> f32) {
		let mut stations = projection.valley.clone();
		for (&s, &level) in projection.channel.iter().zip(&self.levels) {
			let i = stations.partition_point(|&d| d < s);
			if i == 0 || i == stations.len() || stations[i] == s {
				continue;
			}
			let coarse = ValleyRoute::sample_values(&stations, &self.valley_levels, s);
			if level > coarse + self.valley_floor_clearance {
				let t = (s - stations[i - 1]) / (stations[i] - stations[i - 1]);
				let p = self.valley_path[i - 1].lerp(self.valley_path[i], t);
				let reference = ValleyRoute::sample_values(&stations, &self.valley_reference, s);
				stations.insert(i, s);
				self.valley_path.insert(i, p);
				self.valley_levels.insert(i, level);
				self.valley_reference.insert(i, reference);
			}
		}
		if stations.len() != projection.valley.len() {
			self.survey_floodplain(height);
		}
	}

	/// Even a completely straight reach needs a movable grade station
	/// if the chord between its endpoints would bridge low ground.
	pub(super) fn split_unsupported_chord(
		&mut self,
		from: &BasinPoint,
		to: &BasinPoint,
		height: &impl Fn(Vec2) -> f32,
	) {
		if self.path.len() != 2 || from.lake_group.is_some() || to.lake_group.is_some() {
			return;
		}
		let (a, b) = (self.path[0], self.path[1]);
		let steps = (a.distance(b) / SUPPORT_SPACING_M).ceil() as usize;
		let mut worst = 0.0;
		let mut station = None;
		for k in 1..steps {
			let t = k as f32 / steps as f32;
			let p = a.lerp(b, t);
			let gap = from.surface + (to.surface - from.surface) * t - height(p);
			if gap > worst {
				worst = gap;
				station = Some(p);
			}
		}
		if let Some(p) = station {
			self.path.insert(1, p);
		}
	}

	/// A long downhill chord can bridge a hollow even with both ends on
	/// solid ground. Lower its movable ends until the interpolated level
	/// clears the surveyed bed. Work on levels, leaving the native survey
	/// intact for waterfall detection and the graph endpoints fixed.
	fn fit_support(&mut self, height: &impl Fn(Vec2) -> f32, min_grade: f32) {
		let last = self.path.len() - 1;
		if last < 2 {
			return;
		}
		let length: f32 = self.path.windows(2).map(|w| w[0].distance(w[1])).sum();
		let grade = min_grade.max(0.0).min((self.levels[0] - self.levels[last]) / length.max(1.0));
		let mut remaining = length;
		for (i, w) in self.path.windows(2).enumerate() {
			let span = w[0].distance(w[1]);
			remaining = (remaining - span).max(0.0);
			let floor = self.levels[last] + grade * remaining;
			let steps = (span / SUPPORT_SPACING_M).ceil() as usize;
			for k in 1..steps {
				let t = k as f32 / steps as f32;
				let level = self.levels[i] + (self.levels[i + 1] - self.levels[i]) * t;
				let support = height(w[0].lerp(w[1], t));
				let gap = level - support;
				if gap <= 0.0 {
					continue;
				}
				if i == 0 {
					// The head is fixed, so only the downstream end can move.
					self.levels[i + 1] -= gap / t;
				} else if self.levels[i + 1] - gap <= floor {
					// The lower end has used its available fall. Carry the low
					// ground back to the preceding station instead of bridging
					// the depression or trying to cut below the outlet.
					self.levels[i] = self.levels[i].min(support);
					if i + 1 < last {
						self.levels[i + 1] = floor;
					}
				} else {
					self.levels[i] -= gap;
					self.levels[i + 1] -= gap;
				}
			}
		}
		// Propagate cuts downstream without spending the fall reserved
		// for the remainder of the reach.
		let mut remaining = length;
		for i in 1..last {
			let span = self.path[i - 1].distance(self.path[i]);
			remaining = (remaining - span).max(0.0);
			let floor = (self.levels[last] + grade * remaining).min(self.levels[i - 1]);
			let ceiling = (self.levels[i - 1] - grade * span).max(floor);
			self.levels[i] = self.levels[i].clamp(floor, ceiling);
		}
	}

	/// A stream can enter the excavated floodplain kilometres before its
	/// junction. Without this cut the containment rim builds a raised channel
	/// across the valley. Keep the shared endpoints and original route.
	fn fit_to_valley(
		&mut self,
		from: &BasinPoint,
		to: &BasinPoint,
		min_grade: f32,
		floor: impl Fn(Vec2, f32) -> f32,
	) {
		let mut survey = self.terrain_reference.clone();
		let mut perched = false;
		for k in 1..self.path.len() - 1 {
			let native = survey[k];
			survey[k] = floor(self.path[k], native);
			perched |= survey[k] < native && survey[k] < self.levels[k];
		}
		if perched {
			self.terrain_reference = survey;
			let length = self.path.windows(2).map(|w| w[0].distance(w[1])).sum();
			self.solve_profile(from, to, 0.0, length, min_grade);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use procedural_common::Bounds2;
	#[test]
	fn valley_cut_only_lowers_perched_water_and_preserves_downstream_grade() {
		let point = |key, x, h| BasinPoint {
			key: BasinPointKey(key),
			position: Vec2::X * x,
			surface: h,
			radii: Vec2::ZERO,
			rotation: 0.0,
			depth: 8.0,
			contributing_area: 1.0,
			lake_group: None,
		};
		let from = point(1, 0.0, 100.0);
		let to = point(2, 1000.0, 10.0);
		let path = (0..=10).map(|i| Vec2::X * (100.0 * i as f32)).collect();
		let mut stream = BasinReach::proposed(from.key, to.key, path);
		stream.terrain_reference = vec![110.0; 11];
		let grade = 0.001;
		stream.solve_profile(&from, &to, 0.0, 1000.0, grade);
		let original = stream.levels.clone();
		stream.fit_to_valley(&from, &to, grade, |_, _| 105.0);
		assert_eq!(stream.levels, original);
		assert_eq!(stream.terrain_reference, vec![110.0; 11]);
		// A low shelf is followed by a rise. The stream cannot climb back
		// up to the old grade, or spend the last metre of fall too early.
		stream.fit_to_valley(&from, &to, grade, |p, h| if p.x == 400.0 { 0.0 } else { h });
		assert_eq!(&stream.levels[..4], &original[..4]);
		assert!((stream.levels[4] - 10.6).abs() < 0.001);
		assert_eq!(stream.levels[10], to.surface);
		assert!(stream.levels.windows(2).all(|pair| pair[0] - pair[1] >= 0.099));
	}

	#[test]
	fn relief_changes_tributaries_without_inventing_catchment_area() {
		let config = BasinPlanningConfig::default();
		let bounds = Bounds2::from_xz(0.0, 0.0, 10240.0, 10240.0);
		let flat = BasinPlan::propose(bounds, 42, &config, |_| 100.0);
		let hills = BasinPlan::propose(bounds, 42, &config, |p| p.x * 0.1);
		assert_eq!(flat.points.len(), 2);
		assert_eq!(hills.points.len(), 3);
		for plan in [flat, hills] {
			let area: f32 = plan.points.iter().map(|p| p.contributing_area).sum();
			assert!((area - 10240.0_f32.powi(2)).abs() < 10.0);
		}
	}

	#[test]
	fn outlet_selection_penalizes_crossing_an_existing_valley() {
		let point = |id, x, y| {
			let bounds = Bounds2::from_xz(0.0, 0.0, 10240.0, 10240.0);
			let mut p = BasinPlan::propose(bounds, id, &BasinPlanningConfig::default(), |_| 100.0)
				.points
				.remove(0);
			p.position = Vec2::new(x, y);
			p
		};
		let a = point(1, -1000.0, 0.0);
		let b = point(2, 1000.0, 0.0);
		let c = point(3, 0.0, -1000.0);
		let d = point(4, 0.0, 1000.0);
		let cost = |edges| BasinPlan::outlet_cost(&a, &b, edges, &|_| 100.0);
		assert!(cost(&[(&c, &d)]) > cost(&[]) + 10000.0);
	}

	#[test]
	fn tributary_turns_downstream_without_moving_the_join() {
		let mut path = vec![Vec2::ZERO, Vec2::Y * 800.0];
		BasinPlan::turn_into(&mut path, Vec2::X);
		let n = path.len();
		assert_eq!(path[n - 1], Vec2::Y * 800.0);
		assert!(path.windows(2).all(|p| p[1].y > p[0].y));
		assert!((path[n - 1] - path[n - 2]).normalize_or_zero().x > 0.45);
	}
	#[test]
	fn inlet_favours_a_low_sill_and_preserves_the_submerged_endpoint() {
		let mut path = vec![Vec2::ZERO, Vec2::X * 2000.0];
		BasinPlan::fit_inlet(&mut path, 0.0, &|p| 1000.0 - p.x - p.y * 0.3);
		assert!(path.iter().any(|p| p.y > 300.0));
		assert_eq!(path.last(), Some(&(Vec2::X * 2000.0)));
		assert!(path.windows(2).all(|p| p[1].x > p[0].x));
	}

	#[test]
	fn interior_hollow_lowers_a_chord_without_moving_shared_endpoints() {
		let mut reach = BasinReach::proposed(
			BasinPointKey(1),
			BasinPointKey(2),
			(0..=4).map(|i| Vec2::X * i as f32 * 400.0).collect(),
		);
		reach.levels = vec![120.0, 110.0, 100.0, 90.0, 10.0];
		// The low point is between the surveyed stations at 400 and 800 m.
		reach.fit_support(&|p| 50.0 + (p.x - 600.0).abs(), 0.001);
		assert_eq!(reach.levels[0], 120.0);
		assert_eq!(reach.levels[4], 10.0);
		assert!((reach.levels[1] + reach.levels[2]) * 0.5 <= 50.0);
		assert!(reach.levels.windows(2).all(|w| w[0] - w[1] >= 0.399));
	}

	#[test]
	fn lower_inlet_constrains_equal_branches_and_downstream_junctions() {
		let mut plan = BasinPlan::empty(Bounds2::from_xz(0.0, 0.0, 5000.0, 5000.0), 0);
		for (key, position) in [
			(1, Vec2::ZERO),
			(2, Vec2::Y * 1000.0),
			(3, Vec2::X * 1000.0),
			(4, Vec2::X * 2000.0),
			(5, Vec2::X * 3000.0),
		] {
			plan.points.push(BasinPoint {
				key: BasinPointKey(key),
				position,
				surface: 200.0,
				radii: Vec2::ZERO,
				rotation: 0.0,
				depth: 8.0,
				contributing_area: 1.0,
				lake_group: None,
			});
		}
		plan.points[4].lake_group = Some(1);
		plan.points[4].surface = 10.0;
		for (from, to) in [(0, 2), (1, 2), (2, 3), (3, 4)] {
			let (a, b) = (&plan.points[from], &plan.points[to]);
			plan.reaches
				.push(BasinReach::proposed(a.key, b.key, vec![a.position, b.position]));
		}
		let index = plan.points.iter().enumerate().map(|(i, p)| (p.key, i)).collect();
		plan.fit_drainage(&[0, 1, 2, 3, 4], &index, 0.001, &|p| 40.0 + p.distance(Vec2::X * 500.0));
		assert!((plan.points[2].surface - 39.5).abs() < 0.001);
		assert!((plan.points[3].surface - 38.5).abs() < 0.001);
		assert_eq!(plan.points[4].surface, 10.0);
	}
}
