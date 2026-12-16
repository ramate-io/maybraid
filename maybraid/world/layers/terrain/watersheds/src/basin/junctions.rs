//! Resolve connecting valleys before fitting the individual channels.
use crate::basin::{
	routing::ChannelRoute, BasinLakeGrade, BasinPlan, BasinPlanningConfig, BasinPoint,
	BasinPointKey,
};
use bevy_math::Vec2;
use std::collections::BTreeMap;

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
		let budget = config.max_path_vertices.clamp(2, 192);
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

#[cfg(test)]
mod tests {
	use super::*;
	use procedural_common::Bounds2;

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
}
