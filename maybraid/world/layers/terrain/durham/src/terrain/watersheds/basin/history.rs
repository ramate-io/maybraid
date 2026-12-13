//! Local river history follows resolved bends, not a second drainage graph.

use bevy::prelude::*;
use procedural_common::Bounds2;
use terrain_stamps::{
	closest_on_polyline, PolylineRegion, Region2D, RegionNoise, RegionPolylineGradingModulation,
	StampModulation, StampSet,
};
use terrain_watersheds::basin::corridors::{first_collision, CorridorExemption};
use terrain_watersheds::primitive::channel::RiverJunction;
use terrain_watersheds::{
	nodes_from_polyline, BasinFeature, BasinFeatureKind, BasinPlan, BasinReach, HydroNode,
	HydroParams,
};

pub(crate) struct RiverHistory;

impl RiverHistory {
	/// At most two historical bends per reach. Every candidate is admitted in
	/// full or omitted; neither the owning support nor a neighboring river moves.
	pub(crate) fn append(
		plan: &BasinPlan,
		feature: &BasinFeature,
		reach: &BasinReach,
		stamps: &mut StampSet,
		nodes: &mut Vec<HydroNode>,
	) {
		if feature.kind != BasinFeatureKind::River || reach.path.len() != reach.levels.len() {
			return;
		}
		// Project the channel only once per reach, and only if a bend qualifies.
		let stations = std::cell::OnceCell::new();
		let mut admitted = 0;
		let mut accepted_corridors: Vec<(Vec<Vec2>, f32)> = Vec::new();
		for (index, bend) in reach.channel_bends.iter().enumerate() {
			if admitted == 2 {
				break;
			}
			if bend.gradient > 0.008 || bend.amplitude.abs() < reach.channel_half_width * 1.3 {
				continue;
			}
			let span = bend.end - bend.start;
			let arc = stations.get_or_init(|| {
				reach
					.path
					.iter()
					.map(|&p| closest_on_polyline(&reach.valley_path, p).arc_s)
					.collect::<Vec<_>>()
			});
			let samples: Vec<_> = reach
				.path
				.iter()
				.zip(&reach.levels)
				.zip(arc)
				.filter(|(_, s)| **s > bend.start + span * 0.16 && **s < bend.end - span * 0.16)
				.map(|((&p, &h), _)| (p, h))
				.collect();
			if samples.len() < 3 {
				continue;
			}
			let first = samples[0].0;
			let last = samples[samples.len() - 1].0;
			let middle = samples[samples.len() / 2].0;
			let chord = (last - first).normalize_or_zero();
			let left = Vec2::new(-chord.y, chord.x);
			let bulge = (middle - first.lerp(last, 0.5)).dot(left);
			if bulge.abs() < reach.channel_half_width {
				continue;
			}
			let mut outward = left * bulge.signum();
			let width = (reach.channel_half_width * 0.3).clamp(12.0, 30.0);
			let offset = reach.channel_half_width + width + 140.0;
			let available =
				if bend.amplitude > 0.0 { bend.available_left } else { bend.available_right };
			// Use the exposed outer floodplain when it fits. Otherwise a former
			// inner loop may occupy the surveyed space toward the valley axis.
			if available < bend.amplitude.abs() + offset + width + 60.0 {
				let opposite =
					if bend.amplitude > 0.0 { bend.available_right } else { bend.available_left };
				if opposite < (offset - bend.amplitude.abs()).max(0.0) + width + 60.0 {
					continue;
				}
				outward = -outward;
			}
			let path: Vec<_> = samples
				.iter()
				.enumerate()
				.map(|(i, (p, _))| {
					let t = i as f32 / (samples.len() - 1) as f32;
					Self::offset_vertex(
						reach,
						*p,
						outward,
						offset * (0.9 + 0.1 * (std::f32::consts::PI * t).sin()),
					)
				})
				.collect();
			if !Self::safe_path(plan, reach, &path, feature.max_effect_bounds, width + 60.0, false)
				|| !Self::clear_of_corridors(&path, width + 60.0, &accepted_corridors)
			{
				continue;
			}
			let levels: Vec<_> = samples.iter().map(|(_, h)| *h).collect();
			let mut local_corridors = vec![(path.clone(), width + 60.0)];
			// A shallow abandoned channel retains 85% of high incoming relief.
			// It is not a broad cut through a ridge or an unconditionally wet river.
			let datum: Vec<_> = levels.iter().map(|h| h + reach.valley_floor_clearance).collect();
			let scar = RegionPolylineGradingModulation::new(
				Region2D::Polyline(PolylineRegion::new(path.clone(), width)),
				path.clone(),
				datum.iter().map(|h| h - 2.5).collect(),
				0.0,
				35.0,
			)
			.with_retained_relief(datum.clone(), 0.85, Vec2::new(-2.0, 10000.0))
			.depression_only();
			stamps.modulations.push(
				StampModulation::PolylineGrading(scar).bind_to_cell(feature.max_effect_bounds),
			);
			// A separate narrow higher bench follows the same curved former bank.
			let terrace: Vec<_> = path.iter().map(|p| *p + outward * (width + 35.0)).collect();
			if Self::safe_path(plan, reach, &terrace, feature.max_effect_bounds, 55.0, false)
				&& Self::clear_of_corridors(&terrace, 55.0, &accepted_corridors)
			{
				local_corridors.push((terrace.clone(), 55.0));
				let grade = RegionPolylineGradingModulation::new(
					Region2D::Polyline(PolylineRegion::new(terrace.clone(), 20.0)),
					terrace,
					datum.iter().map(|h| h + 3.0).collect(),
					0.0,
					30.0,
				)
				.with_retained_relief(datum, 0.8, Vec2::new(-2.0, 10000.0))
				.depression_only();
				stamps.modulations.push(
					StampModulation::PolylineGrading(grade).bind_to_cell(feature.max_effect_bounds),
				);
			}
			let mut params = HydroParams::default();
			params.rim.width = 6.0;
			params.rim.minimum_containment = true;
			params.apron.width = 20.0;
			params.shore_blend = 3.0;
			params.rim_apron_blend = 3.0;
			params.rim_height = RegionNoise::from_seed(plan.seed ^ index as u32, 0.02, 0.3);
			// Only nearly level scars acquire a standing oxbow. Its own hydraulic
			// key prevents a standing pool from joining an unrelated graded reach.
			// Broad trunks or a measurable fall can sustain a secondary channel.
			// Smaller level bends leave a standing remnant instead.
			if reach.channel_half_width < 70.0 && levels[0] - levels[levels.len() - 1] <= 2.0 {
				// Three-point bends still need two segments; trimming both ends
				// would silently turn their oxbow into a non-rendering singleton.
				let wet_path = if path.len() > 3 { &path[1..path.len() - 1] } else { &path[..] };
				let level = levels[levels.len() - 1] - 0.25;
				let wet_levels = vec![level; wet_path.len()];
				let mut key = BasinPlan::spatial_key(plan.seed ^ 0x0B0A_1700, middle)
					^ reach.key.rotate_left(17)
					^ index as u64;
				if key == BasinPlan::spatial_key(plan.seed ^ 0xBA51_1691, plan.bounds.min) {
					key ^= 1;
				}
				let oxbow: Vec<_> = nodes_from_polyline(
					wet_path,
					&wet_levels,
					width * 0.7,
					2.5,
					&params,
					0.0,
					None,
				)
				.into_iter()
				.map(|n| n.with_body_key(key))
				.collect();
				if Self::clear_of_history(wet_path, width * 0.7 + params.correction_pad(), nodes)
					&& oxbow.iter().all(|n| n.inbounds(feature.max_effect_bounds))
				{
					nodes.extend(oxbow);
				}
			} else {
				// Use the corridor already admitted for the former bank. Ease
				// out and back from exact active-channel endpoints and grades.
				// Adaptive samples cluster at turns. Index-based interpolation
				// would jump across the island at a pair of near-duplicate knots.
				// Parameterize the side channel and its water levels by distance.
				let mut stations = vec![0.0];
				for pair in samples.windows(2) {
					stations.push(
						stations.last().copied().unwrap_or_default()
							+ pair[0].0.distance(pair[1].0),
					);
				}
				let length = stations[stations.len() - 1];
				let mut branch = vec![first];

				for i in 1..16 {
					let t = i as f32 / 16.0;
					let s = length * t;
					let k = stations.partition_point(|&d| d < s).clamp(1, stations.len() - 1);
					let u = (s - stations[k - 1]) / (stations[k] - stations[k - 1]).max(0.001);
					let p = samples[k - 1].0.lerp(samples[k].0, u);
					let arc = (std::f32::consts::PI * t).sin();
					let former = path[k - 1].lerp(path[k], u);
					branch.push(p.lerp(former, arc * arc));
				}
				branch.push(last);
				// Smoothing an inside bend can cut through its island.
				// Keep the smoothest fully checked route that fits. Endpoints
				// and their tangents stay anchored throughout.
				let wet_pad = width + params.correction_pad();
				let admitted_branch = [4, 2, 1, 0].into_iter().find_map(|passes| {
					let mut branch = branch.clone();
					for _ in 0..passes {
						let mut before = branch[1];
						for i in 2..branch.len() - 2 {
							let here = branch[i];
							branch[i] = here.lerp(before.lerp(branch[i + 1], 0.5), 0.5);
							before = here;
						}
					}
					let mut grades = vec![levels[0]];
					for &position in &branch[1..branch.len() - 1] {
						let q = closest_on_polyline(&reach.path, position);
						grades.push(
							reach.levels[q.segment_index]
								+ (reach.levels[q.segment_index + 1]
									- reach.levels[q.segment_index])
									* q.local_t,
						);
					}
					grades.push(levels[levels.len() - 1]);
					let safe = Self::compatible_branch(reach, &branch, &grades, wet_pad)
						&& Self::clear_of_corridors(&branch, wet_pad, &accepted_corridors)
						&& Self::clear_of_history(&branch, wet_pad, nodes)
						&& Self::safe_path(
							plan,
							reach,
							&branch,
							feature.max_effect_bounds,
							wet_pad,
							true,
						);
					safe.then_some((branch, grades))
				});
				if let Some((branch, grades)) = admitted_branch {
					let body = BasinPlan::spatial_key(plan.seed ^ 0xBA51_1691, plan.bounds.min);
					let mut braided: Vec<_> = nodes_from_polyline(
						&branch,
						&grades,
						width,
						reach.depth.min(5.0),
						&params,
						0.0,
						None,
					)
					.into_iter()
					.map(|n| {
						let axis = match &n.primitive.footprint {
							terrain_watersheds::HydroFootprint::Reach(r) => r.b - r.a,
							_ => Vec2::ZERO,
						};
						n.with_body_key(body)
							.with_downstream(axis, reach.contributing_area * 0.15)
							.with_reserved_clearance(1.0)
					})
					.collect();
					let endpoints = reach
						.path
						.iter()
						.position(|p| *p == first)
						.zip(reach.path.iter().position(|p| *p == last));
					let Some((start, end)) = endpoints else { continue };
					let mut branch_key = BasinPlan::spatial_key(plan.seed ^ 0xB4A0_1704, first)
						^ reach.key.rotate_left(23)
						^ index as u64;
					if branch_key == reach.key {
						branch_key ^= 1;
					}
					HydroNode::apply_river_topology_between(
						&mut braided,
						branch_key,
						Self::junction(reach, start),
						Self::junction(reach, end),
					);
					if braided.iter().all(|n| n.inbounds(feature.max_effect_bounds)) {
						nodes.extend(braided);
					}
				}
			}
			accepted_corridors.extend(local_corridors);
			admitted += 1;
		}
	}

	/// Offset each resolved channel corner by its local miter. Translating an
	/// entire bend along one chord normal cuts across its diagonal legs.
	fn offset_vertex(owner: &BasinReach, point: Vec2, side: Vec2, distance: f32) -> Vec2 {
		let Some(i) = owner.path.iter().position(|p| *p == point) else { return point };
		let before = owner.path[..i].iter().rev().find(|p| p.distance_squared(point) > 1e-8);
		let after = owner.path[i + 1..].iter().find(|p| p.distance_squared(point) > 1e-8);
		let incoming = before.map(|p| (point - *p).normalize_or_zero());
		let outgoing = after.map(|p| (*p - point).normalize_or_zero());
		let a = incoming.or(outgoing).unwrap_or(Vec2::X);
		let b = outgoing.unwrap_or(a);
		let n = Vec2::new(-a.y, a.x);
		let m = (n + Vec2::new(-b.y, b.x)).normalize_or_zero();
		point + m * (distance * m.dot(side).signum() / m.dot(n).abs().max(0.5))
	}

	fn junction(owner: &BasinReach, vertex: usize) -> RiverJunction {
		if vertex == 0 {
			RiverJunction::Graph(owner.from.0)
		} else if vertex + 1 == owner.path.len() {
			RiverJunction::Graph(owner.to.0)
		} else {
			RiverJunction::Interior {
				reach: owner.key,
				vertex: owner.path[..=vertex]
					.windows(2)
					.filter(|p| p[0].distance(p[1]) > 1e-4)
					.count(),
			}
		}
	}

	/// Enclose every possible wet remnant AND its narrow terrain shoulders.
	/// Keeping a candidate outside this envelope of every unrelated reach also
	/// separates it from history authored later, regardless of discovery order.
	fn history_radius(reach: &BasinReach) -> f32 {
		let width = (reach.channel_half_width * 0.3).clamp(12.0, 30.0);
		// Corner miters are capped at twice the offset. Include the terrace
		// displacement (width + 35) and its complete 55 m terrain shoulder.
		2.0 * (reach.channel_half_width + width + 140.0) + width + 90.0
	}

	fn clear_of_history(path: &[Vec2], pad: f32, nodes: &[HydroNode]) -> bool {
		nodes.iter().all(|node| match &node.primitive.footprint {
			terrain_watersheds::HydroFootprint::Reach(r) => first_collision(
				path,
				pad,
				&[r.a, r.b],
				r.half_width + node.params.correction_pad(),
				&[],
			)
			.is_none(),
			// River history only emits reach primitives. If a future caller adds
			// another shape, do not silently admit an untested crossing through it.
			_ => false,
		})
	}

	fn clear_of_corridors(path: &[Vec2], pad: f32, prior: &[(Vec<Vec2>, f32)]) -> bool {
		prior
			.iter()
			.all(|(other, radius)| first_collision(path, pad, other, *radius, &[]).is_none())
	}

	fn connection_windows(
		owner: &BasinReach,
		path: &[Vec2],
		pad: f32,
	) -> Option<Vec<CorridorExemption>> {
		let (&first, &last) = path.first().zip(path.last())?;
		let start = closest_on_polyline(&owner.path, first);
		let end = closest_on_polyline(&owner.path, last);
		if start.distance > 0.001 || end.distance > 0.001 || end.arc_s <= start.arc_s {
			return None;
		}
		let length: f32 = path.windows(2).map(|p| p[0].distance(p[1])).sum();
		// Never exempt the central fifth of either path. This leaves an
		// actual separated island between the two local connection regions.
		let incident = ((owner.channel_half_width + pad + 35.0) * 3.0)
			.min(length * 0.4)
			.min((end.arc_s - start.arc_s) * 0.4);
		if incident <= 0.0 {
			return None;
		}
		// ClosestOnPolyline accumulates f32 arc lengths; the corridor solver
		// uses f64. Account only for that accumulated rounding at exact joins.
		let epsilon = ((end.total_len + length) * f32::EPSILON * 8.0).max(0.01);
		Some(vec![
			// These exact T-junction points are authored owner vertices. Only
			// their numerical epsilon may cross a centerline; the surrounding
			// incident-width windows below never permit a later crossing.
			CorridorExemption {
				candidate_range: 0.0..=epsilon,
				other_range: (start.arc_s - epsilon).max(0.0)..=start.arc_s + epsilon,
				allow_crossings: true,
			},
			CorridorExemption {
				candidate_range: (length - epsilon).max(0.0)..=length + epsilon,
				other_range: (end.arc_s - epsilon).max(0.0)..=end.arc_s + epsilon,
				allow_crossings: true,
			},
			CorridorExemption {
				candidate_range: 0.0..=incident,
				other_range: (start.arc_s - incident).max(0.0)..=start.arc_s + incident,
				allow_crossings: false,
			},
			CorridorExemption {
				candidate_range: (length - incident)..=length,
				other_range: (end.arc_s - incident).max(0.0)..=end.arc_s + incident,
				allow_crossings: false,
			},
		])
	}

	/// Endpoint levels are solved graph data, not a second interpolated ramp.
	/// At a confluence the overlap must remain level-compatible; a shortcut may
	/// not double back along the owner's grade or introduce a steep step.
	fn compatible_branch(owner: &BasinReach, path: &[Vec2], levels: &[f32], pad: f32) -> bool {
		if path.len() < 3
			|| levels.len() != path.len()
			|| owner.levels.len() != owner.path.len()
			|| levels.iter().any(|h| !h.is_finite())
			|| levels.windows(2).any(|h| h[1] > h[0])
		{
			return false;
		}
		let sample = |p: Vec2| {
			let q = closest_on_polyline(&owner.path, p);
			let i = q.segment_index;
			let h = owner.levels[i] + (owner.levels[i + 1] - owner.levels[i]) * q.local_t;
			let axis = owner.path[i + 1] - owner.path[i];
			let grade = (owner.levels[i] - owner.levels[i + 1]) / axis.length().max(0.001);
			(q.distance, h, grade, axis.normalize_or_zero())
		};
		for i in [0, path.len() - 1] {
			let (distance, level, owner_grade, axis) = sample(path[i]);
			if distance > 0.001 || (level - levels[i]).abs() > 0.001 {
				return false;
			}
			let segment = if i == 0 { 0 } else { i - 1 };
			let delta = path[segment + 1] - path[segment];
			let grade = (levels[segment] - levels[segment + 1]) / delta.length().max(0.001);
			if delta.normalize_or_zero().dot(axis) < 0.5
				|| (grade - owner_grade).abs() > (owner_grade.abs() * 0.5).max(0.001)
			{
				return false;
			}
		}
		for (i, segment) in path.windows(2).enumerate() {
			let count = (segment[0].distance(segment[1]) / 12.0).ceil().max(1.0) as usize;
			for j in 0..=count {
				let t = j as f32 / count as f32;
				let (distance, owner_level, _, _) = sample(segment[0].lerp(segment[1], t));
				let level = levels[i] + (levels[i + 1] - levels[i]) * t;
				if distance < owner.channel_half_width + pad && (level - owner_level).abs() > 0.15 {
					return false;
				}
			}
		}
		true
	}

	fn safe_path(
		plan: &BasinPlan,
		owner: &BasinReach,
		path: &[Vec2],
		bounds: Bounds2,
		pad: f32,
		connected: bool,
	) -> bool {
		if path.len() < 2
			|| path.iter().any(|p| !p.is_finite())
			|| terrain_watersheds::basin::routing::ChannelRoute::self_crosses(path)
		{
			return false;
		}
		if path.iter().any(|p| {
			!bounds.contains(*p - Vec2::splat(pad)) || !bounds.contains(*p + Vec2::splat(pad))
		}) {
			return false;
		}
		// Full capsule-vs-capsule segment tests, including crossings between
		// sparse vertices. Unrelated reaches reserve their future history too.
		let extent = |points: &[Vec2]| {
			points.iter().fold(
				(Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
				|(lo, hi), &p| (lo.min(p), hi.max(p)),
			)
		};
		let (lo, hi) = extent(path);
		for reach in &plan.reaches {
			let radius = if reach.key == owner.key {
				reach.channel_half_width + 35.0
			} else {
				Self::history_radius(reach)
			};
			let (other_lo, other_hi) = extent(&reach.path);
			let margin = Vec2::splat(pad + radius);
			if !other_lo.cmple(hi + margin).all() || !other_hi.cmpge(lo - margin).all() {
				continue;
			}
			let exemptions = if reach.key == owner.key && connected {
				let Some(windows) = Self::connection_windows(owner, path, pad) else {
					return false;
				};
				windows
			} else {
				Vec::new()
			};
			if first_collision(path, pad, &reach.path, radius, &exemptions).is_some() {
				return false;
			}
		}
		// An affine transform turns each buffered ellipse into a unit circle.
		// Test entire segments. Scaling by 1+pad/min_radius encloses a true
		// Euclidean buffer, including the diagonal of strongly elongated lakes.
		plan.points
			.iter()
			// Zero-radius lake-group points are submerged graph junctions,
			// not additional lake footprints.
			.filter(|lake| lake.lake_group.is_some() && lake.radii.min_element() > 0.0)
			.all(|lake| {
				let radii =
					lake.radii * (1.0 + (pad + 260.0) / lake.radii.min_element().max(0.001));
				let (sin, cos) = lake.rotation.sin_cos();
				let local = |p: Vec2| {
					let d = p - lake.position;
					Vec2::new(cos * d.x + sin * d.y, -sin * d.x + cos * d.y) / radii
				};
				path.windows(2).all(|p| {
					let a = local(p[0]);
					let b = local(p[1]);
					let delta = b - a;
					let t = (-a.dot(delta) / delta.length_squared().max(1e-12)).clamp(0.0, 1.0);
					(a + delta * t).length_squared() > 1.0
				})
			})
	}
}

#[cfg(test)]
mod tests {
	use crate::terrain::stamps::shared::OffsetControllerGrid;
	use crate::terrain::watersheds::basin::history::RiverHistory;
	use crate::terrain::watersheds::basin::{BasinFeatureCell, DrainageComplexCell};
	use bevy::prelude::*;
	use terrain_stamps::{StampModulation, StampSet};
	use terrain_watersheds::{BasinFeatureKind, BasinPlanningConfig, HydroElevation};

	#[test]
	fn production_bends_emit_bounded_repeatable_history() -> anyhow::Result<()> {
		let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
		let mut scars = 0;
		let mut wet_nodes = 0;
		let mut visible_scars = 0;
		for seed in [42, 71, 127] {
			let regional = crate::terrain::regional::RegionalTerrain::from_config(
				&crate::TerrainConfig::new(seed),
				&crate::TerrainStampConfigs::from_world_seed(seed),
				owner,
			);
			let plan = DrainageComplexCell::build_plan(
				owner,
				seed,
				&BasinPlanningConfig::default(),
				|p| regional.height_at(p.x, p.y),
			);
			for feature in plan.features.iter().filter(|f| f.kind == BasinFeatureKind::River) {
				for reach in plan.reaches.iter().filter(|r| feature.reach_keys.contains(&r.key)) {
					let mut stamps = StampSet::empty();
					let mut nodes = Vec::new();
					RiverHistory::append(&plan, feature, reach, &mut stamps, &mut nodes);
					let mut again = StampSet::empty();
					let mut again_nodes = Vec::new();
					RiverHistory::append(&plan, feature, reach, &mut again, &mut again_nodes);
					assert_eq!(format!("{stamps:?}{nodes:?}"), format!("{again:?}{again_nodes:?}"));
					assert!(stamps.modulations.len() <= 4);
					assert!(nodes.iter().all(|node| node.inbounds(feature.max_effect_bounds)));
					for node in &nodes {
						if let HydroElevation::Reach(profile) = &node.primitive.elevation {
							assert!(profile.surface_a >= profile.surface_b);
						}
					}
					scars += stamps.modulations.len();
					for modulation in &stamps.modulations {
						let StampModulation::CellBound { inner, .. } = modulation else { continue };
						let StampModulation::PolylineGrading(grade) = inner.as_ref() else {
							continue;
						};
						let p = grade.path[grade.path.len() / 2];
						let incoming = grade.grade_at(p.x, p.y) + 80.0;
						let after = modulation.modify_elevation(incoming, p.x, p.y);
						visible_scars += usize::from(incoming - after > 0.25);
						assert!(after > incoming - 22.0, "history must preserve the high ridge");
					}
					wet_nodes += nodes.len();
					let realized =
						BasinFeatureCell::realize(owner, &plan, feature).ok_or_else(|| {
							anyhow::anyhow!("history escaped feature {}", feature.slot)
						})?;
					assert!(realized.stamps.modulations.len() >= stamps.modulations.len() + 1);
					let outside = feature.max_effect_bounds.max + Vec2::splat(1.0);
					assert_eq!(stamps.apply_elevation(900.0, outside.x, outside.y), 900.0);
				}
			}
		}
		println!("production river history: {scars} scars/terraces, {wet_nodes} side-water nodes");
		assert!(scars > 0, "historical landforms must survive production admission");
		assert!(visible_scars > 0, "admitted scar must change the composed height");
		assert!(wet_nodes > 0, "production bends must include an oxbow or connected side channel");
		Ok(())
	}

	fn fixture() -> (procedural_common::Bounds2, terrain_watersheds::BasinReach) {
		use procedural_common::Bounds2;
		use terrain_watersheds::{BasinPointKey, BasinReach};
		let bounds = Bounds2 { min: Vec2::splat(-2000.0), max: Vec2::splat(2000.0) };
		let reach = BasinReach {
			key: 1,
			from: BasinPointKey(1),
			to: BasinPointKey(2),
			path: vec![Vec2::new(-1000.0, 0.0), Vec2::new(1000.0, 0.0)],
			levels: vec![10.0, 9.0],
			terrain_reference: vec![15.0; 2],
			valley_path: vec![Vec2::new(-1000.0, 0.0), Vec2::new(1000.0, 0.0)],
			valley_levels: vec![10.0, 9.0],
			valley_reference: vec![15.0; 2],
			channel_bends: Vec::new(),
			channel_half_width: 40.0,
			valley_half_width: 500.0,
			valley_half_widths: vec![500.0; 2],
			valley_floor_clearance: 4.0,
			valley_side_slope: 0.05,
			valley_side_slopes: vec![0.05; 2],
			grade_falloff: 200.0,
			depth: 6.0,
			contributing_area: 10000.0,
		};
		(bounds, reach)
	}

	#[test]
	fn dry_barrier_and_other_reach_guard_reject_nonlocal_wet_connections() {
		use terrain_watersheds::BasinPlan;
		let (bounds, reach) = fixture();
		let mut plan = BasinPlan::empty(bounds, 42);
		plan.reaches.push(reach.clone());
		let side = vec![Vec2::new(-300.0, 300.0), Vec2::new(0.0, 400.0), Vec2::new(300.0, 300.0)];
		assert!(RiverHistory::safe_path(&plan, &reach, &side, bounds, 80.0, false));
		assert!(!RiverHistory::safe_path(&plan, &reach, &reach.path, bounds, 80.0, false));
		assert!(!RiverHistory::safe_path(&plan, &reach, &reach.path, bounds, 80.0, true));
		let mut other = reach.clone();
		other.key = 2;
		other.path = side.clone();
		plan.reaches.push(other);
		assert!(!RiverHistory::safe_path(&plan, &reach, &side, bounds, 80.0, true));
	}

	#[test]
	fn local_offsets_clear_diagonal_channel_legs() {
		let (bounds, mut reach) = fixture();
		reach.path =
			vec![Vec2::new(-800.0, -400.0), Vec2::new(0.0, 400.0), Vec2::new(800.0, -400.0)];
		let mut plan = terrain_watersheds::BasinPlan::empty(bounds, 42);
		plan.reaches.push(reach.clone());
		let translated: Vec<_> = reach.path.iter().map(|p| *p + Vec2::Y * 200.0).collect();
		assert!(!RiverHistory::safe_path(&plan, &reach, &translated, bounds, 80.0, false));
		let offset: Vec<_> = reach
			.path
			.iter()
			.map(|p| RiverHistory::offset_vertex(&reach, *p, Vec2::Y, 200.0))
			.collect();
		assert!(RiverHistory::safe_path(&plan, &reach, &offset, bounds, 80.0, false));
	}

	#[test]
	fn submerged_junction_marker_is_not_a_lake_ellipse() {
		let (bounds, reach) = fixture();
		let mut plan = terrain_watersheds::BasinPlan::empty(bounds, 42);
		plan.reaches.push(reach.clone());
		plan.points.push(terrain_watersheds::BasinPoint {
			key: terrain_watersheds::BasinPointKey(9),
			position: Vec2::new(0.0, 400.0),
			surface: 9.0,
			radii: Vec2::ZERO,
			rotation: 0.0,
			depth: 2.0,
			contributing_area: 100.0,
			lake_group: Some(9),
		});
		let path = [Vec2::new(-300.0, 400.0), Vec2::new(300.0, 400.0)];
		assert!(RiverHistory::safe_path(&plan, &reach, &path, bounds, 20.0, false));
		plan.points[0].radii = Vec2::new(100.0, 200.0);
		assert!(!RiverHistory::safe_path(&plan, &reach, &path, bounds, 20.0, false));
	}

	#[test]
	fn branch_may_join_only_at_solved_local_endpoints() {
		let (bounds, reach) = fixture();
		let mut plan = terrain_watersheds::BasinPlan::empty(bounds, 42);
		plan.reaches.push(reach.clone());
		let branch = vec![
			Vec2::new(-800.0, 0.0),
			Vec2::new(-700.0, 10.0),
			Vec2::new(-400.0, 250.0),
			Vec2::new(0.0, 350.0),
			Vec2::new(400.0, 250.0),
			Vec2::new(700.0, 10.0),
			Vec2::new(800.0, 0.0),
		];
		let levels: Vec<_> = branch.iter().map(|p| 9.5 - p.x * 0.0005).collect();
		assert!(RiverHistory::compatible_branch(&reach, &branch, &levels, 20.0));
		assert!(RiverHistory::safe_path(&plan, &reach, &branch, bounds, 20.0, true));
		let mut wrong = levels.clone();
		wrong[0] += 0.1;
		assert!(!RiverHistory::compatible_branch(&reach, &branch, &wrong, 20.0));
		wrong = levels.clone();
		wrong[1] = wrong[0] - 0.3;
		assert!(!RiverHistory::compatible_branch(&reach, &branch, &wrong, 20.0));
		let mut crossing = branch.clone();
		crossing[3].y = -50.0;
		assert!(!RiverHistory::safe_path(&plan, &reach, &crossing, bounds, 20.0, true));
		let mut near_miss = branch.clone();
		near_miss[3].y = 50.0;
		assert!(!RiverHistory::safe_path(&plan, &reach, &near_miss, bounds, 20.0, true));
	}

	#[test]
	fn full_corridors_reserve_unrelated_future_history_and_detect_tiny_crossings() {
		let (bounds, reach) = fixture();
		let mut plan = terrain_watersheds::BasinPlan::empty(bounds, 42);
		plan.reaches.push(reach.clone());
		let path = vec![Vec2::new(-300.0, 400.0), Vec2::new(300.0, 400.0)];
		let mut other = reach.clone();
		other.key = 2;
		other.path = vec![Vec2::new(-1000.0, 650.0), Vec2::new(1000.0, 650.0)];
		plan.reaches.push(other);
		// Active channels alone are separated; a later remnant can reach this
		// corridor. Admission must already account for it, independent of order.
		assert!(!RiverHistory::safe_path(&plan, &reach, &path, bounds, 20.0, false));
		let params = terrain_watersheds::HydroParams::default();
		let prior = terrain_watersheds::nodes_from_polyline(
			&[Vec2::new(11.0, 399.0), Vec2::new(11.0, 401.0)],
			&[9.0, 9.0],
			1.0,
			1.0,
			&params,
			0.0,
			None,
		);
		assert!(!RiverHistory::clear_of_history(&path, 1.0, &prior));
	}

	#[test]
	fn branch_topology_uses_owner_interior_vertex_identities() -> anyhow::Result<()> {
		use terrain_watersheds::primitive::channel::RiverJunction;
		let (_, mut owner) = fixture();
		owner.path = vec![Vec2::ZERO, Vec2::ZERO, Vec2::X * 100.0, Vec2::X * 200.0];
		assert_eq!(RiverHistory::junction(&owner, 0), RiverJunction::Graph(owner.from.0));
		assert_eq!(
			RiverHistory::junction(&owner, 2),
			RiverJunction::Interior { reach: owner.key, vertex: 1 }
		);
		assert_eq!(RiverHistory::junction(&owner, 3), RiverJunction::Graph(owner.to.0));
		let mut nodes = terrain_watersheds::nodes_from_polyline(
			&[Vec2::X * 100.0, Vec2::new(150.0, 50.0), Vec2::X * 200.0],
			&[10.0, 9.5, 9.0],
			12.0,
			3.0,
			&terrain_watersheds::HydroParams::default(),
			0.0,
			None,
		);
		terrain_watersheds::HydroNode::apply_river_topology_between(
			&mut nodes,
			90,
			RiverHistory::junction(&owner, 2),
			RiverHistory::junction(&owner, 3),
		);
		let start = nodes
			.first()
			.and_then(|n| n.river_topology)
			.ok_or_else(|| anyhow::anyhow!("missing branch start"))?;
		let end = nodes
			.last()
			.and_then(|n| n.river_topology)
			.ok_or_else(|| anyhow::anyhow!("missing branch end"))?;
		assert_eq!(start.endpoints[0], RiverHistory::junction(&owner, 2));
		assert_eq!(end.endpoints[1], RiverHistory::junction(&owner, 3));
		Ok(())
	}
}
