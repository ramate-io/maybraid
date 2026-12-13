//! Local river history follows resolved bends, not a second drainage graph.

use bevy::prelude::*;
use procedural_common::Bounds2;
use terrain_stamps::{
	closest_on_polyline, PolylineRegion, Region2D, RegionNoise, RegionPolylineGradingModulation,
	StampModulation, StampSet,
};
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
					*p + outward * offset * (0.9 + 0.1 * (std::f32::consts::PI * t).sin())
				})
				.collect();
			if !Self::safe_path(plan, reach, &path, feature.max_effect_bounds, width + 60.0, false)
			{
				continue;
			}
			let levels: Vec<_> = samples.iter().map(|(_, h)| *h).collect();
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
			if Self::safe_path(plan, reach, &terrace, feature.max_effect_bounds, 55.0, false) {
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
				if oxbow.iter().all(|n| n.inbounds(feature.max_effect_bounds)) {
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
				let mut grades = vec![levels[0]];
				for i in 1..16 {
					let t = i as f32 / 16.0;
					let s = length * t;
					let k = stations.partition_point(|&d| d < s).clamp(1, stations.len() - 1);
					let u = (s - stations[k - 1]) / (stations[k] - stations[k - 1]).max(0.001);
					let p = samples[k - 1].0.lerp(samples[k].0, u);
					let arc = (std::f32::consts::PI * t).sin();
					branch.push(p + outward * (offset * 0.86 * arc * arc));
					grades.push(levels[k - 1] + (levels[k] - levels[k - 1]) * u);
				}
				branch.push(last);
				grades.push(levels[levels.len() - 1]);
				if Self::safe_path(
					plan,
					reach,
					&branch,
					feature.max_effect_bounds,
					width + 60.0,
					true,
				) {
					let body = BasinPlan::spatial_key(plan.seed ^ 0xBA51_1691, plan.bounds.min);
					let braided: Vec<_> = nodes_from_polyline(
						&branch,
						&grades,
						width,
						reach.depth.min(5.0),
						&params,
						0.0,
						None,
					)
					.into_iter()
					.enumerate()
					.map(|(i, n)| {
						n.with_body_key(body)
							.with_downstream(
								branch[(i + 1).min(branch.len() - 1)]
									- branch[i.min(branch.len() - 1)],
								reach.contributing_area * 0.15,
							)
							.with_reserved_clearance(1.0)
					})
					.collect();
					if braided.iter().all(|n| n.inbounds(feature.max_effect_bounds)) {
						nodes.extend(braided);
					}
				}
			}
			admitted += 1;
		}
	}

	fn safe_path(
		plan: &BasinPlan,
		owner: &BasinReach,
		path: &[Vec2],
		bounds: Bounds2,
		pad: f32,
		connected: bool,
	) -> bool {
		if path.len() < 2 || terrain_watersheds::basin::routing::ChannelRoute::self_crosses(path) {
			return false;
		}
		// A candidate usually occupies only a few hundred metres of a 41 km
		// basin. Rule out disjoint polylines once before the fine surveys.
		let extent = |points: &[Vec2]| {
			points.iter().fold(
				(Vec2::splat(f32::INFINITY), Vec2::splat(f32::NEG_INFINITY)),
				|(lo, hi), &p| (lo.min(p), hi.max(p)),
			)
		};
		let (lo, hi) = extent(path);
		let nearby: Vec<_> = plan
			.reaches
			.iter()
			.filter(|r| {
				if connected && r.key == owner.key {
					return false;
				}
				let (a, b) = extent(&r.path);
				let margin = Vec2::splat(r.channel_half_width + pad + 36.0);
				a.cmple(hi + margin).all() && b.cmpge(lo - margin).all()
			})
			.collect();
		path.windows(2).all(|segment| {
			let count = (segment[0].distance(segment[1]) / 24.0).ceil().max(1.0) as usize;
			(0..=count).all(|i| {
				let p = segment[0].lerp(segment[1], i as f32 / count as f32);
				bounds.contains(p - Vec2::splat(pad))
					&& bounds.contains(p + Vec2::splat(pad))
					&& !plan.points.iter().filter(|lake| lake.lake_group.is_some()).any(|lake| {
						let (sin, cos) = lake.rotation.sin_cos();
						let d = p - lake.position;
						let local = Vec2::new(cos * d.x + sin * d.y, -sin * d.x + cos * d.y);
						(local / (lake.radii + Vec2::splat(pad + 260.0))).length_squared() <= 1.0
					}) && nearby.iter().all(|reach| {
					closest_on_polyline(&reach.path, p).distance
						> reach.channel_half_width + pad + 35.0
				})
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

	#[test]
	fn dry_barrier_and_other_reach_guard_reject_nonlocal_wet_connections() {
		use procedural_common::Bounds2;
		use terrain_watersheds::{BasinPlan, BasinPointKey, BasinReach};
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
		let mut plan = BasinPlan::empty(bounds, 42);
		plan.reaches.push(reach.clone());
		let side = vec![Vec2::new(-300.0, 300.0), Vec2::new(0.0, 400.0), Vec2::new(300.0, 300.0)];
		assert!(RiverHistory::safe_path(&plan, &reach, &side, bounds, 80.0, false));
		assert!(!RiverHistory::safe_path(&plan, &reach, &reach.path, bounds, 80.0, false));
		assert!(RiverHistory::safe_path(&plan, &reach, &reach.path, bounds, 80.0, true));
		let mut other = reach.clone();
		other.key = 2;
		other.path = side.clone();
		plan.reaches.push(other);
		assert!(!RiverHistory::safe_path(&plan, &reach, &side, bounds, 80.0, true));
	}
}
