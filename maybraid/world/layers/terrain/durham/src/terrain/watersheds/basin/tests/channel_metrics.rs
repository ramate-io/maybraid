//! Production-plan diagnostics: channel bends are measured separately from the valley.

use crate::terrain::regional::RegionalTerrain;
use crate::terrain::stamps::shared::OffsetControllerGrid;
use crate::terrain::watersheds::basin::tests::seed;
use crate::terrain::watersheds::basin::{BasinFeatureCell, DrainageComplexCell};
use crate::terrain::watersheds::HydroComplexCell;
use crate::terrain::{PreWatershedTerrain, Terrain, TerrainCellLayout};
use bevy::prelude::Vec2;
use lod::gen::Id;
use lod::hcsg::{GenerationContext, HcsgStorage};
use terrain_watersheds::{
	BasinFeatureKind, BasinPlan, BasinPlanningConfig, BasinReach, HydroComplex,
};

// Keep diagnostic sampling on the coarse valley, independently of final channel bends.
fn valley_path(reach: &BasinReach) -> &[Vec2] {
	&reach.valley_path
}
fn valley_levels(reach: &BasinReach) -> &[f32] {
	&reach.valley_levels
}

struct PathMetrics<'a> {
	path: &'a [Vec2],
	length: f32,
}

impl<'a> PathMetrics<'a> {
	fn new(path: &'a [Vec2]) -> Self {
		Self { path, length: path.windows(2).map(|p| p[0].distance(p[1])).sum() }
	}

	fn at(&self, distance: f32) -> Vec2 {
		let mut remaining = distance.max(0.0);
		for pair in self.path.windows(2) {
			let length = pair[0].distance(pair[1]);
			if remaining <= length && length > 1e-6 {
				return pair[0].lerp(pair[1], remaining / length);
			}
			remaining -= length;
		}
		self.path.last().copied().unwrap_or(Vec2::ZERO)
	}

	fn level_at(&self, levels: &[f32], distance: f32) -> f32 {
		let mut remaining = distance.max(0.0);
		for (i, pair) in self.path.windows(2).enumerate() {
			let length = pair[0].distance(pair[1]);
			if remaining <= length && length > 1e-6 {
				return levels[i] + (levels[i + 1] - levels[i]) * remaining / length;
			}
			remaining -= length;
		}
		levels.last().copied().unwrap_or(0.0)
	}

	fn sinuosity(&self) -> f32 {
		self.length / self.at(0.0).distance(self.at(self.length)).max(1.0)
	}

	fn lateral_span(&self) -> f32 {
		let start = self.at(0.0);
		let axis = (self.at(self.length) - start).normalize_or_zero();
		self.path.iter().map(|p| (p - start).perp_dot(axis).abs()).fold(0.0, f32::max)
	}

	/// Count sustained signed turns, not smoothing vertices or tiny wiggles.
	/// Independent arc resampling keeps extra hydraulic mouth vertices irrelevant.
	fn bends(&self, spacing: f32) -> (usize, f32) {
		let count = (self.length / spacing).floor() as usize;
		let mut previous_sign = 0.0_f32;
		let mut run_angle = 0.0_f32;
		let mut run_span = 0.0;
		let mut bends = 0;
		let mut total_span = 0.0;
		for i in 1..count {
			let a = self.at((i - 1) as f32 * spacing);
			let b = self.at(i as f32 * spacing);
			let c = self.at((i + 1) as f32 * spacing);
			let incoming = (b - a).normalize_or_zero();
			let outgoing = (c - b).normalize_or_zero();
			let angle = incoming.perp_dot(outgoing).atan2(incoming.dot(outgoing));
			if angle.abs() < 0.25_f32.to_radians() {
				continue;
			}
			if previous_sign != 0.0 && previous_sign != angle.signum() {
				if run_angle.abs() >= 10.0_f32.to_radians() {
					bends += 1;
					total_span += run_span;
				}
				run_angle = 0.0;
				run_span = 0.0;
			}
			previous_sign = angle.signum();
			run_angle += angle;
			run_span += spacing;
		}
		if run_angle.abs() >= 10.0_f32.to_radians() {
			bends += 1;
			total_span += run_span;
		}
		(bends, total_span / bends.max(1) as f32)
	}

	fn has_proper_crossing(&self) -> bool {
		for (i, a) in self.path.windows(2).enumerate() {
			for b in self.path.windows(2).skip(i + 2) {
				let ab = a[1] - a[0];
				let cd = b[1] - b[0];
				let denominator = ab.perp_dot(cd);
				if denominator.abs() < 1e-6 {
					continue;
				}
				let t = (b[0] - a[0]).perp_dot(cd) / denominator;
				let u = (b[0] - a[0]).perp_dot(ab) / denominator;
				if (1e-5..1.0 - 1e-5).contains(&t) && (1e-5..1.0 - 1e-5).contains(&u) {
					return true;
				}
			}
		}
		false
	}
}

fn assert_reach_contract(plan: &BasinPlan, reach: &BasinReach) -> anyhow::Result<()> {
	let from = plan
		.points
		.iter()
		.find(|p| p.key == reach.from)
		.ok_or_else(|| anyhow::anyhow!("missing from point for {}", reach.key))?;
	let to = plan
		.points
		.iter()
		.find(|p| p.key == reach.to)
		.ok_or_else(|| anyhow::anyhow!("missing to point for {}", reach.key))?;
	assert_eq!(reach.valley_path.len(), reach.valley_levels.len());
	assert_eq!(reach.valley_path.len(), reach.valley_reference.len());
	assert_eq!(reach.valley_path.first(), Some(&from.position));
	assert_eq!(reach.valley_path.last(), Some(&to.position));
	let valley_length = PathMetrics::new(&reach.valley_path).length;
	for bend in &reach.channel_bends {
		let available =
			if bend.amplitude >= 0.0 { bend.available_left } else { bend.available_right };
		assert!(bend.start >= 0.0 && bend.end > bend.start && bend.end <= valley_length + 0.01);
		assert!(bend.amplitude.is_finite() && bend.gradient.is_finite());
		assert!(
			bend.amplitude.abs() + bend.bank_clearance <= available + 0.01,
			"channel {} exceeds surveyed bank clearance",
			reach.key
		);
	}

	assert!(reach.path.len() >= 2);
	assert_eq!(reach.path.len(), reach.levels.len());
	assert_eq!(reach.path.first(), Some(&from.position));
	assert_eq!(reach.path.last(), Some(&to.position));
	assert_eq!(reach.levels.first(), Some(&from.surface));
	assert_eq!(reach.levels.last(), Some(&to.surface));
	assert!(reach.path.iter().all(|p| p.is_finite() && plan.bounds.contains(*p)));
	assert!(reach
		.levels
		.iter()
		.all(|h| h.is_finite() && *h <= from.surface + 0.001 && *h >= to.surface - 0.001));
	assert!(reach.levels.windows(2).all(|p| p[0] >= p[1] - 0.001));
	assert!(
		!PathMetrics::new(&reach.path).has_proper_crossing(),
		"channel {} crosses itself",
		reach.key
	);
	Ok(())
}

#[test]
fn bend_metrics_ignore_collinear_refinement_and_detect_crossings() {
	let bowed: Vec<_> = (0..=24)
		.map(|i| {
			let t = i as f32 / 24.0;
			Vec2::new(600.0 * (t * std::f32::consts::TAU * 2.0).sin(), t * 6000.0)
		})
		.collect();
	let mut refined = Vec::new();
	for pair in bowed.windows(2) {
		refined.extend([pair[0], pair[0].lerp(pair[1], 0.3), pair[0].lerp(pair[1], 0.7)]);
	}
	refined.extend(bowed.last().copied());
	let original = PathMetrics::new(&bowed);
	let dense = PathMetrics::new(&refined);
	assert_eq!(original.bends(250.0).0, dense.bends(250.0).0);
	assert!(original.bends(250.0).0 >= 4, "distinct reversals must be counted");
	assert!((original.sinuosity() - dense.sinuosity()).abs() < 1e-5);
	assert!(!original.has_proper_crossing());
	let crossing = [Vec2::ZERO, Vec2::splat(100.0), Vec2::new(0.0, 100.0), Vec2::new(100.0, 0.0)];
	assert!(PathMetrics::new(&crossing).has_proper_crossing());
}

#[test]
fn production_channels_preserve_contracts_across_eight_seeds() -> anyhow::Result<()> {
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	for world_seed in [42, 71, 127, 256, 7, 19, 314, 4096] {
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let mut cx = GenerationContext::new(&storage);
		let graph = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(owner))
			.ok_or_else(|| anyhow::anyhow!("missing production channel graph seed={world_seed}"))?;
		let regional = RegionalTerrain::gather(&mut cx, owner)
			.ok_or_else(|| anyhow::anyhow!("missing regional survey seed={world_seed}"))?;
		assert!(graph.plan.is_valid());
		assert!(!graph.plan.reaches.is_empty());
		for reach in &graph.plan.reaches {
			assert_reach_contract(&graph.plan, reach)?;
			let channel = PathMetrics::new(&reach.path);
			let valley = PathMetrics::new(valley_path(reach));
			let mut local_slopes = Vec::new();
			let mut hydraulic_slopes = Vec::new();
			let mut near_relief = Vec::new();
			let mut far_relief = Vec::new();
			let mut gentle_high_wall_stations = 0;
			// Fixed 31 interior surveys per final reach; no fine terrain generated.
			for i in 1..32 {
				let s = valley.length * i as f32 / 32.0;
				let before = valley.at((s - 125.0).max(0.0));
				let after = valley.at((s + 125.0).min(valley.length));
				let p = valley.at(s);
				hydraulic_slopes.push(
					(valley.level_at(valley_levels(reach), (s + 125.0).min(valley.length))
						- valley.level_at(valley_levels(reach), (s - 125.0).max(0.0)))
					.abs() / ((s + 125.0).min(valley.length) - (s - 125.0).max(0.0)).max(1.0),
				);
				let tangent = (after - before).normalize_or_zero();
				let side = Vec2::new(-tangent.y, tangent.x);
				let height = |q: Vec2| regional.height_at(q.x, q.y);
				local_slopes
					.push((height(after) - height(before)).abs() / before.distance(after).max(1.0));
				let lateral_relief = |distance| {
					(height(p + side * distance) - height(p))
						.max(height(p - side * distance) - height(p))
						.max(0.0)
				};
				near_relief.push(lateral_relief(250.0));
				far_relief.push(lateral_relief(1000.0));
				if local_slopes.last().copied().unwrap_or(1.0) < 0.018
					&& lateral_relief(250.0) < 30.0
					&& lateral_relief(1000.0) > 280.0
				{
					gentle_high_wall_stations += 1;
				}
			}
			let q = |values: &mut Vec<f32>, fraction: f32| {
				values.sort_by(f32::total_cmp);
				values[(fraction * (values.len() - 1) as f32) as usize]
			};
			let slope = q(&mut local_slopes, 0.5);
			let steep_slope = q(&mut local_slopes, 0.9);
			let near = q(&mut near_relief, 0.5);
			let far = q(&mut far_relief, 0.5);
			let hydraulic_slope = q(&mut hydraulic_slopes, 0.5);
			let hydraulic_steep_slope = q(&mut hydraulic_slopes, 0.9);
			let class = if hydraulic_slope < 0.018 {
				"hydraulic_gentle"
			} else if hydraulic_slope >= 0.05 {
				"hydraulic_steep"
			} else {
				"hydraulic_mixed"
			};
			let (bends250, span250) = channel.bends(250.0);
			let (bends1000, _) = channel.bends(1000.0);
			let authored_bends = reach.channel_bends.len();
			let loops = reach.channel_bends.iter().filter(|b| b.loopback > 0.0).count();
			let max_floor = reach.valley_half_widths.iter().copied().fold(0.0, f32::max);
			let min_floor = reach.valley_half_widths.iter().copied().fold(f32::INFINITY, f32::min);
			assert!(min_floor > 0.0 && max_floor <= reach.valley_half_width);
			assert_eq!(reach.valley_half_widths.len(), reach.valley_path.len());
			assert_eq!(reach.valley_side_slopes.len(), reach.valley_path.len());
			let max_amplitude =
				reach.channel_bends.iter().map(|b| b.amplitude.abs()).fold(0.0, f32::max);
			let minimum_bend_span = reach
				.channel_bends
				.iter()
				.map(|b| b.end - b.start)
				.reduce(f32::min)
				.unwrap_or(0.0);

			let max_grade = reach
				.path
				.windows(2)
				.zip(reach.levels.windows(2))
				.map(|(p, h)| (h[0] - h[1]).abs() / p[0].distance(p[1]).max(0.01))
				.fold(0.0, f32::max);
			eprintln!("channel-metrics seed={world_seed} key={} class={class} vertices={} length_m={:.1} sinuosity={:.5} valley_sinuosity={:.5} channel_valley_length_ratio={:.5} lateral_m={:.1} bends250={bends250} bends1000={bends1000} bend_span250_m={span250:.1} native_slope_p50={slope:.5} native_slope_p90={steep_slope:.5} hydraulic_slope_p50={hydraulic_slope:.5} hydraulic_slope_p90={hydraulic_steep_slope:.5} near_relief250_m={near:.1} wall_relief1000_m={far:.1} max_grade={max_grade:.5} authored_bends={authored_bends} loops={loops} min_floor_m={min_floor:.1} max_floor_m={max_floor:.1} max_amplitude_m={max_amplitude:.1} minimum_bend_span_m={minimum_bend_span:.1} gentle_high_wall_stations={gentle_high_wall_stations}", reach.key,reach.path.len(),channel.length,channel.sinuosity(),valley.sinuosity(),channel.length/valley.length.max(1.0),channel.lateral_span());
		}
		assert_eq!(storage.len::<PreWatershedTerrain>(), 0);
		assert_eq!(storage.len::<Terrain>(), 0);
	}
	Ok(())
}

fn inside_lake(plan: &BasinPlan, p: Vec2) -> bool {
	plan.points.iter().any(|point| {
		if point.lake_group.is_none() || point.radii.min_element() <= 0.0 {
			return false;
		}
		let d = p - point.position;
		let (sin, cos) = point.rotation.sin_cos();
		let q = Vec2::new(cos * d.x + sin * d.y, -sin * d.x + cos * d.y) / point.radii;
		q.length_squared() <= 1.0
	})
}

/// These probes intentionally exercise fine composition, separately from the
/// planning test's no-fine-terrain contract. No meshes or rendering are generated.
#[test]
fn composed_channel_bend_apices_and_midpoints_remain_wet() -> anyhow::Result<()> {
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	for world_seed in [42, 71, 127, 256] {
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let mut cx = GenerationContext::new(&storage);
		let graph = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(owner))
			.ok_or_else(|| anyhow::anyhow!("missing graph seed={world_seed}"))?;
		let layout = cx
			.get_or_generate::<TerrainCellLayout>(Id::Universal)
			.ok_or_else(|| anyhow::anyhow!("missing terrain layout"))?;
		let mut candidates = Vec::new();
		for (reach_index, reach) in graph.plan.reaches.iter().enumerate() {
			if reach.path.len() < 3 {
				continue;
			}
			let apex = (1..reach.path.len() - 1)
				.filter(|&i| !inside_lake(&graph.plan, reach.path[i]))
				.map(|i| {
					(
						i,
						terrain_stamps::closest_on_polyline(valley_path(reach), reach.path[i])
							.distance,
					)
				})
				.max_by(|a, b| a.1.total_cmp(&b.1));
			if let Some((apex, offset)) = apex {
				let max_grade = reach
					.path
					.windows(2)
					.zip(reach.levels.windows(2))
					.map(|(p, h)| (h[0] - h[1]).abs() / p[0].distance(p[1]).max(0.01))
					.fold(0.0, f32::max);
				candidates.push((reach_index, apex, offset, max_grade));
			}
		}
		candidates.sort_by(|a, b| b.2.total_cmp(&a.2).then(a.0.cmp(&b.0)));
		let first = candidates
			.first()
			.copied()
			.ok_or_else(|| anyhow::anyhow!("no exposed channel apex seed={world_seed}"))?;
		let second = candidates
			.iter()
			.filter(|c| c.0 != first.0)
			.max_by(|a, b| a.3.total_cmp(&b.3))
			.copied()
			.ok_or_else(|| anyhow::anyhow!("no second exposed channel seed={world_seed}"))?;
		let mut minimum_depth = f32::INFINITY;
		for (index, apex, offset, _) in [first, second] {
			let reach = &graph.plan.reaches[index];
			let points = [
				reach.path[apex],
				reach.path[apex - 1].lerp(reach.path[apex], 0.5),
				reach.path[apex].lerp(reach.path[apex + 1], 0.5),
			];
			for p in points {
				let id = Id::from_cell(layout.fine_cell_bounds_containing(p.x, p.y));
				let terrain = cx
					.get_or_generate::<Terrain>(id)
					.ok_or_else(|| anyhow::anyhow!("missing composed terrain at {p:?}"))?;
				let hydro = cx
					.get_or_generate::<HydroComplexCell>(id)
					.ok_or_else(|| anyhow::anyhow!("missing composed water at {p:?}"))?;
				let surface = hydro.complex.surface_at(p.x, p.y).ok_or_else(|| {
					anyhow::anyhow!(
						"channel disconnected seed={world_seed} reach={} at {p:?}",
						reach.key
					)
				})?;
				let bed = terrain.sdf.terrain().height_at_with_all_modulations(p.x, p.y);
				let depth = surface - bed;
				assert!(depth.is_finite() && depth >= 2.9,
					"dry bend seed={world_seed} reach={} offset={offset} p={p:?} bed={bed} surface={surface}",reach.key);
				minimum_depth = minimum_depth.min(depth);
			}
		}
		eprintln!(
			"channel-wet seed={world_seed} probes=6 min_depth_m={minimum_depth:.3} fine_cells={}",
			storage.len::<Terrain>()
		);
	}
	Ok(())
}

#[test]
fn moving_channel_does_not_move_the_broad_valley_grade() -> anyhow::Result<()> {
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	let mut plan =
		DrainageComplexCell::build_plan(owner, 42, &BasinPlanningConfig::default(), |_| 400.0);
	let descriptor = plan
		.features
		.iter()
		.find(|f| f.kind == BasinFeatureKind::River && !f.reach_keys.is_empty())
		.cloned()
		.ok_or_else(|| anyhow::anyhow!("no river fixture"))?;
	let index = plan
		.reaches
		.iter()
		.position(|r| descriptor.reach_keys.contains(&r.key) && r.path.len() >= 3)
		.ok_or_else(|| anyhow::anyhow!("no movable channel vertex"))?;
	let before = BasinFeatureCell::realize(owner, &plan, &descriptor)
		.ok_or_else(|| anyhow::anyhow!("fixture support missing"))?;
	let reach = &mut plan.reaches[index];
	let i = reach.path.len() / 2;
	let original = reach.path[i];
	let tangent = (reach.path[i + 1] - reach.path[i - 1]).normalize_or_zero();
	let normal = Vec2::new(-tangent.y, tangent.x);
	let width = reach.channel_half_width;
	reach.path[i] += normal * 10.0;
	let after = BasinFeatureCell::realize(owner, &plan, &descriptor)
		.ok_or_else(|| anyhow::anyhow!("moved channel escaped reserved support"))?;
	let before_hydro = HydroComplex::new(plan.bounds, 42).with_hydro(before.nodes.clone());
	let after_hydro = HydroComplex::new(plan.bounds, 42).with_hydro(after.nodes.clone());
	let mut changed_hydro = 0.0_f32;
	let mut graded_samples = 0;
	for along in [-width, 0.0, width] {
		for across in [-1.25, -0.75, 0.0, 0.75, 1.25] {
			let p = original + tangent * along + normal * width * across;
			let a = before.stamps.apply_elevation(1000.0, p.x, p.y);
			let b = after.stamps.apply_elevation(1000.0, p.x, p.y);
			assert_eq!(a, b, "broad valley followed channel displacement at {p:?}");
			graded_samples += usize::from(a < 999.0);
			changed_hydro = changed_hydro.max(
				(before_hydro.modify_elevation(a, p.x, p.y)
					- after_hydro.modify_elevation(b, p.x, p.y))
				.abs(),
			);
		}
	}
	assert!(graded_samples > 0, "fixture must exercise actual broad grading");
	assert!(changed_hydro > 0.01, "moving a channel must change hydraulic geometry");
	Ok(())
}

#[test]
fn realized_side_water_survives_terrain_composition() -> anyhow::Result<()> {
	use crate::terrain::watersheds::basin::history::RiverHistory;
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	let mut probes = 0;
	let mut branches = 0;
	for world_seed in [42, 71, 127, 256, 7, 19, 314, 4096] {
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let mut cx = GenerationContext::new(&storage);
		let graph = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(owner))
			.ok_or_else(|| anyhow::anyhow!("missing drainage graph"))?;
		let layout = cx
			.get_or_generate::<TerrainCellLayout>(Id::Universal)
			.ok_or_else(|| anyhow::anyhow!("missing terrain layout"))?;
		let plan = &graph.plan;
		for feature in plan.features.iter().filter(|f| f.kind == BasinFeatureKind::River) {
			for reach in plan.reaches.iter().filter(|r| feature.reach_keys.contains(&r.key)) {
				let mut nodes = Vec::new();
				RiverHistory::append(
					plan,
					feature,
					reach,
					&mut terrain_stamps::StampSet::empty(),
					&mut nodes,
				);
				for node in nodes {
					let p = node.sample_point();
					let id = Id::from_cell(layout.fine_cell_bounds_containing(p.x, p.y));
					let terrain = cx
						.get_or_generate::<Terrain>(id)
						.ok_or_else(|| anyhow::anyhow!("missing terrain at {p:?}"))?;
					let hydro = cx
						.get_or_generate::<HydroComplexCell>(id)
						.ok_or_else(|| anyhow::anyhow!("missing water at {p:?}"))?;
					let surface = hydro.complex.surface_at(p.x, p.y).ok_or_else(|| {
						anyhow::anyhow!("side water missing seed={world_seed} at {p:?}")
					})?;
					let bed = terrain.sdf.terrain().height_at_with_all_modulations(p.x, p.y);
					let depth = surface - bed;
					let body = BasinPlan::spatial_key(plan.seed ^ 0xBA51_1691, plan.bounds.min);
					let kind = if node.body_key == Some(body) {
						branches += 1;
						let terrain_watersheds::HydroFootprint::Reach(segment) =
							&node.primitive.footprint
						else {
							anyhow::bail!("side channel missing its directed segment")
						};
						let mut previous = f32::INFINITY;
						for q in [segment.a, p, segment.b] {
							let id = Id::from_cell(layout.fine_cell_bounds_containing(q.x, q.y));
							let actual = cx
								.get_or_generate::<HydroComplexCell>(id)
								.and_then(|cell| cell.complex.surface_at(q.x, q.y))
								.ok_or_else(|| {
									anyhow::anyhow!("missing branch surface at {q:?}")
								})?;
							assert!(
								actual <= previous + 0.02
									&& (actual - node.surface_level(q)).abs() <= 0.02,
								"branch deviates from its grade for seed {world_seed} at {q:?}"
							);
							previous = actual;
						}
						"branch"
					} else {
						"oxbow"
					};
					eprintln!("side-water seed={world_seed} reach={} kind={kind} x={:.2} z={:.2} depth_m={depth:.3}",reach.key,p.x,p.y);
					assert!(
						depth.is_finite() && depth > 0.0,
						"dry {kind} seed={world_seed} at {p:?}"
					);
					probes += 1;
				}
			}
		}
	}
	assert!(probes > branches, "no isolated oxbows");
	assert!(branches > 0, "no connected side channels");
	Ok(())
}

mod downhill;
mod width;
