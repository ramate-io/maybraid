//! Exact polyline capsule conflicts with paired arclength exemptions.
use bevy_math::Vec2;
use std::ops::RangeInclusive;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PathEnd {
	Start,
	End,
}
#[derive(Debug, Clone)]
pub struct CorridorExemption {
	pub candidate_range: RangeInclusive<f32>,
	pub other_range: RangeInclusive<f32>,
	pub allow_crossings: bool,
}
impl CorridorExemption {
	pub fn shared_endpoint(
		candidate: &[Vec2],
		candidate_end: PathEnd,
		other: &[Vec2],
		other_end: PathEnd,
		distance: f32,
	) -> Option<Self> {
		fn endpoint(p: &[Vec2], e: PathEnd) -> Option<Vec2> {
			match e {
				PathEnd::Start => p.first(),
				PathEnd::End => p.last(),
			}
			.copied()
		}
		if endpoint(candidate, candidate_end)?.distance(endpoint(other, other_end)?) > 0.001 {
			return None;
		}
		let range = |p: &[Vec2], e| {
			let length = path_length(p);
			let d = distance.max(0.0).min(length);
			match e {
				PathEnd::Start => 0.0..=d,
				PathEnd::End => length - d..=length,
			}
		};
		Some(Self {
			candidate_range: range(candidate, candidate_end),
			other_range: range(other, other_end),
			allow_crossings: false,
		})
	}
	/// Caller certifies that both intervals lie wholly inside the named lake.
	pub fn submerged(
		candidate_range: RangeInclusive<f32>,
		other_range: RangeInclusive<f32>,
		candidate_lake: u64,
		other_lake: u64,
		candidate_level: f32,
		other_level: f32,
	) -> Option<Self> {
		(candidate_lake == other_lake
			&& candidate_level.is_finite()
			&& other_level.is_finite()
			&& (candidate_level - other_level).abs() <= 0.001)
			.then_some(Self { candidate_range, other_range, allow_crossings: true })
	}
}
#[derive(Debug, Clone, Copy)]
pub struct CorridorCollision {
	pub candidate_point: Vec2,
	pub other_point: Vec2,
	pub candidate_arc: f32,
	pub other_arc: f32,
	pub candidate_segment: usize,
	pub other_segment: usize,
	pub is_crossing: bool,
}
fn path_length(p: &[Vec2]) -> f32 {
	path_length64(p) as f32
}
fn path_length64(p: &[Vec2]) -> f64 {
	p.windows(2)
		.map(|p| {
			let d = p[1] - p[0];
			dot(d, d).sqrt()
		})
		.sum()
}

fn dot(a: Vec2, b: Vec2) -> f64 {
	f64::from(a.x) * f64::from(b.x) + f64::from(a.y) * f64::from(b.y)
}
fn cross(a: Vec2, b: Vec2) -> f64 {
	f64::from(a.x) * f64::from(b.y) - f64::from(a.y) * f64::from(b.x)
}
fn intersect(a: (f64, f64), b: (f64, f64)) -> Option<(f64, f64)> {
	let p = (a.0.max(b.0), a.1.min(b.1));
	(p.0 <= p.1).then_some(p)
}
fn linear_range(origin: f64, delta: f64, lo: f64, hi: f64) -> Option<(f64, f64)> {
	if lo > hi {
		return None;
	}
	if delta.abs() < 1e-14 {
		return (origin >= lo && origin <= hi).then_some((0.0, 1.0));
	}
	let a = (lo - origin) / delta;
	let b = (hi - origin) / delta;
	intersect((0.0, 1.0), (a.min(b), a.max(b)))
}
fn circle_interval(start: Vec2, delta: Vec2, center: Vec2, radius: f64) -> Option<(f64, f64)> {
	let offset = start - center;
	let a = dot(delta, delta);
	let b = 2.0 * dot(offset, delta);
	let c = dot(offset, offset) - radius * radius;
	if a < 1e-16 {
		return (c <= 0.0).then_some((0.0, 1.0));
	}
	let disc = b * b - 4.0 * a * c;
	if disc < 0.0 {
		return None;
	}
	intersect((0.0, 1.0), ((-b - disc.sqrt()) / (2.0 * a), (-b + disc.sqrt()) / (2.0 * a)))
}
fn capsule_interval(a: Vec2, b: Vec2, c: Vec2, d: Vec2, r: f64) -> Option<(f64, f64)> {
	let delta = b - a;
	let axis = d - c;
	let length2 = dot(axis, axis);
	let mut result = circle_interval(a, delta, c, r);
	let mut include = |interval: Option<(f64, f64)>| {
		if let Some(value) = interval {
			result =
				Some(result.map(|old| (old.0.min(value.0), old.1.max(value.1))).unwrap_or(value));
		}
	};
	include(circle_interval(a, delta, d, r));
	if length2 > 1e-16 {
		let along = linear_range(dot(a - c, axis) / length2, dot(delta, axis) / length2, 0.0, 1.0);
		let across = linear_range(
			cross(a - c, axis),
			cross(delta, axis),
			-r * length2.sqrt(),
			r * length2.sqrt(),
		);
		include(along.and_then(|x| across.and_then(|y| intersect(x, y))));
	}
	result
}
fn broad_overlap(a: Vec2, b: Vec2, c: Vec2, d: Vec2, r: f32) -> bool {
	let lo = a.min(b) - Vec2::splat(r);
	let hi = a.max(b) + Vec2::splat(r);
	let ol = c.min(d);
	let oh = c.max(d);
	lo.x <= oh.x && hi.x >= ol.x && lo.y <= oh.y && hi.y >= ol.y
}
fn exempt_interval(
	e: &CorridorExemption,
	cp: f64,
	cl: f64,
	op: f64,
	ol: f64,
	u0: f64,
	du: f64,
	ct: f64,
	ot: f64,
) -> Option<(f64, f64)> {
	let candidate = linear_range(
		cp,
		cl,
		if *e.candidate_range.start() <= 0.0 {
			f64::NEG_INFINITY
		} else {
			f64::from(*e.candidate_range.start())
		},
		// Public ranges are f32. An endpoint obtained by rounding the same
		// f64 total must include the actual last point, not exclude its last ULP.
		if *e.candidate_range.end() >= ct as f32 {
			f64::INFINITY
		} else {
			f64::from(*e.candidate_range.end())
		},
	)?;
	if ol <= 1e-12 {
		return e.other_range.contains(&(op as f32)).then_some(candidate);
	}
	let lo = if *e.other_range.start() <= 0.0 {
		f64::NEG_INFINITY
	} else {
		(f64::from(*e.other_range.start()) - op) / ol
	};
	let hi = if *e.other_range.end() >= ot as f32 {
		f64::INFINITY
	} else {
		(f64::from(*e.other_range.end()) - op) / ol
	};
	if hi < 0.0 || lo > 1.0 || lo > hi {
		return None;
	}
	intersect(
		candidate,
		linear_range(
			u0,
			du,
			if lo <= 0.0 { f64::NEG_INFINITY } else { lo },
			if hi >= 1.0 { f64::INFINITY } else { hi },
		)?,
	)
}
/// First forbidden contact along the candidate. At closed exemption boundaries,
/// returns the infimum of the forbidden interval. Both half-widths are included.
pub fn first_collision(
	candidate: &[Vec2],
	candidate_half_width: f32,
	other: &[Vec2],
	other_half_width: f32,
	exemptions: &[CorridorExemption],
) -> Option<CorridorCollision> {
	scan(
		candidate,
		other,
		candidate_half_width.max(0.0) + other_half_width.max(0.0),
		exemptions,
		false,
	)
}
/// First nonparallel intersection, including interior polyline vertices, away
/// from a common global endpoint. Collinear overlap is handled by first_collision.
pub fn first_proper_crossing(candidate: &[Vec2], other: &[Vec2]) -> Option<CorridorCollision> {
	scan(candidate, other, 0.0, &[], true)
}
fn scan(
	candidate: &[Vec2],
	other: &[Vec2],
	radius: f32,
	exemptions: &[CorridorExemption],
	crossings_only: bool,
) -> Option<CorridorCollision> {
	let mut cp = 0.0_f64;
	let ct = path_length64(candidate);
	let ot = path_length64(other);
	let mut best: Option<CorridorCollision> = None;
	for (i, p) in candidate.windows(2).enumerate() {
		let delta = p[1] - p[0];
		let cl = dot(delta, delta).sqrt();
		let mut op = 0.0_f64;
		for (j, q) in other.windows(2).enumerate() {
			let axis = q[1] - q[0];
			let length2 = dot(axis, axis);
			let ol = length2.sqrt();
			if broad_overlap(p[0], p[1], q[0], q[1], radius) {
				let u0 = if length2 > 1e-16 { dot(p[0] - q[0], axis) / length2 } else { 0.0 };
				let du = if length2 > 1e-16 { dot(delta, axis) / length2 } else { 0.0 };
				let covered =
					|e: &CorridorExemption| exempt_interval(e, cp, cl, op, ol, u0, du, ct, ot);
				let mut hit = None;
				if !crossings_only {
					if let Some((lo, hi)) =
						capsule_interval(p[0], p[1], q[0], q[1], f64::from(radius))
					{
						let mut cursor = lo;
						let mut entirely_covered = false;
						for _ in 0..=exemptions.len() {
							let end = exemptions
								.iter()
								.filter_map(covered)
								.filter(|r| r.0 <= cursor + 1e-12 && r.1 >= cursor)
								.map(|r| r.1)
								.fold(cursor, f64::max);
							if end >= hi
								&& exemptions
									.iter()
									.filter_map(covered)
									.any(|r| r.0 <= cursor + 1e-12 && r.1 >= hi)
							{
								entirely_covered = true;
								break;
							}
							if end <= cursor {
								break;
							}
							cursor = end;
						}
						if !entirely_covered && cursor <= hi {
							hit = Some((cursor, false));
						}
					}
				}
				// Subtract in f64. Rounding a long segment in f32 can
				// move a true endpoint fractionally inside both segments.
				let a = p[1].as_dvec2() - p[0].as_dvec2();
				let b = q[1].as_dvec2() - q[0].as_dvec2();
				let d = q[0].as_dvec2() - p[0].as_dvec2();
				let determinant = a.perp_dot(b);
				if determinant.abs() > 1e-12 {
					let t = d.perp_dot(b) / determinant;
					let u = d.perp_dot(a) / determinant;
					if (0.0..=1.0).contains(&t) && (0.0..=1.0).contains(&u) {
						let endpoint = (i == 0 && t == 0.0 || i + 2 == candidate.len() && t == 1.0)
							&& (j == 0 && u == 0.0 || j + 2 == other.len() && u == 1.0);
						let exempt = exemptions.iter().any(|e| {
							e.allow_crossings && covered(e).is_some_and(|x| t >= x.0 && t <= x.1)
						});
						if !endpoint && !exempt && hit.is_none_or(|h| t < h.0) {
							hit = Some((t, true));
						}
					}
				} else if !crossings_only && d.perp_dot(a) == 0.0 && du.abs() > 1e-12 {
					// A shared endpoint exempts bank contact only. Collinear
					// backtracking along a receiver would give two grades at
					// the very same XZ, even inside the junction collar.
					if let Some((lo, hi)) =
						linear_range(u0, du, 0.0, 1.0).and_then(|r| intersect(r, (0.0, 1.0)))
					{
						if (hi - lo) * cl > 0.001
							&& !exemptions.iter().any(|e| {
								e.allow_crossings
									&& covered(e).is_some_and(|x| x.0 <= lo && x.1 >= hi)
							}) && hit.is_none_or(|h| lo < h.0)
						{
							hit = Some((lo, true));
						}
					}
				}
				if let Some((t, is_crossing)) = hit {
					let u = (u0 + du * t).clamp(0.0, 1.0);
					let collision = CorridorCollision {
						candidate_point: p[0] + delta * t as f32,
						other_point: q[0] + axis * u as f32,
						candidate_arc: (cp + t * cl) as f32,
						other_arc: (op + u * ol) as f32,
						candidate_segment: i,
						other_segment: j,
						is_crossing,
					};
					if best.is_none_or(|old| collision.candidate_arc < old.candidate_arc) {
						best = Some(collision);
					}
				}
			}
			op += ol;
		}
		if best.is_some() {
			break;
		}
		cp += cl;
	}
	best
}
#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn shared_endpoint_exempts_banks_but_never_a_retraced_centerline() {
		let join = Vec2::new(-6758.4355, -7114.2754);
		let a = [Vec2::new(-5177.735, -2560.6511), join];
		let b = [Vec2::new(-5949.9204, -447.33984), join];
		assert!(first_proper_crossing(&a, &b).is_none());
		let a = [Vec2::ZERO, Vec2::X * 200.];
		let b = [Vec2::X * 100., Vec2::X * 200.];
		let limits = CorridorExemption::shared_endpoint(&a, PathEnd::End, &b, PathEnd::End, 500.);
		assert!(first_collision(&a, 30., &b, 30., limits.as_slice()).is_some());
	}
	#[test]
	fn long_polyline_endpoints_are_not_false_secondary_crossings() -> anyhow::Result<()> {
		for count in [17, 63, 128] {
			let a: Vec<_> =
				(0..=count).map(|i| Vec2::new(i as f32 * 317.13, i as f32 * 71.37)).collect();
			let shared = a.last().copied().ok_or_else(|| anyhow::anyhow!("empty fixture"))?;
			let b: Vec<_> = (0..=count)
				.map(|i| {
					let t = (count - i) as f32;
					shared + Vec2::new(-t * 317.13, t * 71.37)
				})
				.collect();
			assert!(
				first_proper_crossing(&a, &b).is_none(),
				"false endpoint crossing count={count}"
			);
			let exemption =
				CorridorExemption::shared_endpoint(&a, PathEnd::End, &b, PathEnd::End, 500.0)
					.ok_or_else(|| anyhow::anyhow!("missing common endpoint"))?;
			assert!(
				first_collision(&a, 10.0, &b, 10.0, &[exemption]).is_none(),
				"f32 total rejected shared endpoint count={count}"
			);
		}
		Ok(())
	}

	#[test]
	fn capsule_entry_is_exact_and_first_along_candidate() -> anyhow::Result<()> {
		let a = [Vec2::ZERO, Vec2::new(100.0, 0.0)];
		let b = [
			Vec2::new(80.0, -20.0),
			Vec2::new(80.0, 20.0),
			Vec2::new(30.0, 20.0),
			Vec2::new(30.0, -20.0),
		];
		let h = first_collision(&a, 3.0, &b, 7.0, &[])
			.ok_or_else(|| anyhow::anyhow!("missed corridor"))?;
		assert!((h.candidate_arc - 20.0).abs() < 0.001);
		assert!((h.candidate_point.distance(h.other_point) - 10.0).abs() < 0.001);
		assert_eq!(h.other_segment, 2);
		Ok(())
	}
	#[test]
	fn endpoint_exemption_does_not_hide_later_overlap_or_crossing() -> anyhow::Result<()> {
		let a = [Vec2::ZERO, Vec2::new(100.0, 0.0)];
		let b = [Vec2::ZERO, Vec2::new(100.0, 1.0)];
		let e = CorridorExemption::shared_endpoint(&a, PathEnd::Start, &b, PathEnd::Start, 20.0)
			.ok_or_else(|| anyhow::anyhow!("missing endpoint"))?;
		let h = first_collision(&a, 3.0, &b, 3.0, &[e])
			.ok_or_else(|| anyhow::anyhow!("whole reach exempt"))?;
		assert!((h.candidate_arc - 20.0).abs() < 0.01);
		let b = [Vec2::ZERO, Vec2::new(10.0, 5.0), Vec2::new(15.0, -5.0), Vec2::new(100.0, -5.0)];
		let e = CorridorExemption::shared_endpoint(&a, PathEnd::Start, &b, PathEnd::Start, 50.0)
			.ok_or_else(|| anyhow::anyhow!("missing endpoint"))?;
		let h = first_collision(&a, 1.0, &b, 1.0, &[e])
			.ok_or_else(|| anyhow::anyhow!("secondary crossing hidden"))?;
		assert!(h.is_crossing && (h.candidate_arc - 12.5).abs() < 0.001);
		Ok(())
	}
	#[test]
	fn same_lake_equal_level_overlap_can_be_exempt() -> anyhow::Result<()> {
		let a = [Vec2::new(-20.0, 0.0), Vec2::new(20.0, 0.0)];
		let b = [Vec2::new(0.0, -20.0), Vec2::new(0.0, 20.0)];
		assert!(first_proper_crossing(&a, &b).is_some());
		assert!(CorridorExemption::submerged(0.0..=40.0, 0.0..=40.0, 1, 2, 100.0, 100.0).is_none());
		assert!(CorridorExemption::submerged(0.0..=40.0, 0.0..=40.0, 1, 1, 100.0, 102.0).is_none());
		let e = CorridorExemption::submerged(0.0..=40.0, 0.0..=40.0, 1, 1, 100.0, 100.0)
			.ok_or_else(|| anyhow::anyhow!("missing lake exemption"))?;
		assert!(first_collision(&a, 4.0, &b, 4.0, &[e]).is_none());
		Ok(())
	}
	#[test]
	fn endcaps_and_disjoint_paths_do_not_depend_on_vertex_samples() -> anyhow::Result<()> {
		let a = [Vec2::new(-20.0, 5.0), Vec2::new(20.0, 5.0)];
		let b = [Vec2::ZERO, Vec2::new(0.0, -20.0)];
		let h = first_collision(&a, 5.0, &b, 5.0, &[])
			.ok_or_else(|| anyhow::anyhow!("endcap missed"))?;
		assert!((h.candidate_arc - (20.0 - 75.0_f32.sqrt())).abs() < 0.001);
		assert!(first_collision(&a, 2.0, &b, 2.0, &[]).is_none());
		Ok(())
	}
}
