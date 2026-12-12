use crate::terrain::host::{mesh_assets, TerrainCoverage};
use crate::terrain::watersheds::basin::*;
use crate::terrain::{
	PreWatershedTerrain, Terrain, TerrainCellLayout, TerrainConfig, TerrainMeshAssets,
	TerrainStampConfigs,
};
use lod::hcsg::{universal_bounds, HcsgStorage};
use terrain_watersheds::{BasinPlanningConfig, HydroComplex};

fn seed(storage: &HcsgStorage, world_seed: u32) {
	storage.seed(TerrainStampConfigs::from_world_seed(world_seed), universal_bounds());
	storage.seed(WatershedConfigs::default().with_seed(world_seed), universal_bounds());
	storage.seed::<TerrainMeshAssets>(
		mesh_assets(
			TerrainConfig::new(world_seed),
			Handle::default(),
			TerrainCoverage::FinePatch,
			1,
		),
		universal_bounds(),
	);
	storage.seed(TerrainCellLayout::default(), universal_bounds());
}

#[test]
fn cold_reverse_eviction_and_cancel_retry_never_generate_fine_terrain() -> anyhow::Result<()> {
	let cell = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(-1, 0);
	let mut snapshots = Vec::new();
	for reverse in [false, true] {
		let storage = HcsgStorage::default();
		seed(&storage, 127);
		// Cancel in dependency discovery, then retry with a fresh context. Partial
		// immutable inputs may be cached; no partially resolved graph is published.
		let calls = std::cell::Cell::new(0usize);
		let stale = || {
			let n = calls.get() + 1;
			calls.set(n);
			n > 8
		};
		let cancelled = GenerationContext::with_stale(&storage, &stale)
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(cell));
		assert!(cancelled.is_none());
		assert_eq!(storage.len::<DrainageComplexCell>(), 0);
		let mut cx = GenerationContext::new(&storage);
		let mut ids = cx.original_ids_for::<BasinCell>(cell);
		if reverse {
			ids.reverse();
		}
		for OriginalId(id) in ids {
			cx.get_or_generate::<BasinCell>(id)
				.ok_or_else(|| anyhow::anyhow!("missing proposal"))?;
		}
		let graph = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(cell))
			.ok_or_else(|| anyhow::anyhow!("missing resolved graph"))?;
		assert!(graph.plan.is_valid());
		assert!(!graph.plan.features.is_empty());
		let before = format!("{:?}", graph.plan);
		storage.clear::<DrainageComplexCell>();
		storage.clear::<BasinCell>();
		let rebuilt = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(cell))
			.ok_or_else(|| anyhow::anyhow!("missing rebuilt graph"))?;
		assert_eq!(before, format!("{:?}", rebuilt.plan));
		assert_eq!(storage.len::<PreWatershedTerrain>(), 0);
		assert_eq!(storage.len::<Terrain>(), 0);
		snapshots.push(before);
	}
	assert_eq!(snapshots[0], snapshots[1]);
	Ok(())
}

#[test]
fn feature_ids_support_and_adjacent_local_gathers_match() -> anyhow::Result<()> {
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	let config = BasinPlanningConfig::default();
	let plan = DrainageComplexCell::build_plan(owner, 127, &config, |p| 400.0 + p.y * 0.004);
	let features: Vec<_> = plan
		.features
		.iter()
		.map(|f| {
			BasinFeatureCell::realize(owner, &plan, f)
				.ok_or_else(|| anyhow::anyhow!("feature {} escaped reserved support", f.slot))
		})
		.collect::<anyhow::Result<_>>()?;
	assert!(!features.is_empty());
	for feature in &features {
		let id = BasinFeatureCell::id_for(owner, feature.slot);
		assert_eq!(
			BasinFeatureCell::owner_and_slot(id),
			Some((Id::from_cell(owner), feature.slot))
		);
		for node in &feature.nodes {
			assert!(node.inbounds(bounds2(feature.cell)));
		}
	}
	let all: Vec<_> = features.iter().flat_map(|f| f.nodes.clone()).collect();
	let full = HydroComplex::new(plan.bounds, 127).with_hydro(all.clone());
	for point in plan.points.iter().filter(|p| p.lake_group.is_some()) {
		for size in [160.0, 320.0, 640.0] {
			for left in [false, true] {
				let p = point.position;
				let min = p - Vec2::new(if left { size } else { 0.0 }, size * 0.5);
				let bounds = Bounds2 { min, max: min + Vec2::splat(size) };
				let nodes: Vec<_> =
					all.iter().filter(|n| n.correction_intersects(bounds)).cloned().collect();
				let local = HydroComplex::new(bounds, 127).with_hydro(nodes);
				assert_eq!(full.surface_at(p.x, p.y), local.surface_at(p.x, p.y));
				assert_eq!(
					full.modify_elevation(450.0, p.x, p.y),
					local.modify_elevation(450.0, p.x, p.y)
				);
			}
		}
	}
	Ok(())
}

#[test]
fn every_lake_lobe_has_a_wet_reserved_connection_after_backfill() -> anyhow::Result<()> {
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	for world_seed in [42, 71, 127] {
		let plan = DrainageComplexCell::build_plan(
			owner,
			world_seed,
			&BasinPlanningConfig::default(),
			|p| 400.0 + p.y * 0.004 + (p.x * 0.0007).sin() * 90.0,
		);
		let features: Vec<_> = plan
			.features
			.iter()
			.map(|f| {
				BasinFeatureCell::realize(owner, &plan, f)
					.ok_or_else(|| anyhow::anyhow!("feature {} support missing", f.slot))
			})
			.collect::<anyhow::Result<_>>()?;
		let all: Vec<_> = features.iter().flat_map(|f| f.nodes.clone()).collect();
		let complex = HydroComplex::new(plan.bounds, world_seed).with_hydro(all);
		for lake in features.iter().filter(|f| f.kind == BasinFeatureKind::Lake) {
			let mut neck_count = 0;
			for node in &lake.nodes {
				let HydroFootprint::Reach(reach) = &node.primitive.footprint else {
					continue;
				};
				neck_count += 1;
				for i in 0..=100 {
					let p = reach.a + (reach.b - reach.a) * (i as f32 / 100.0);
					let mut incoming = 400.0 + p.y * 0.004 + (p.x * 0.0007).sin() * 90.0;
					for feature in &features {
						incoming = feature.stamps.apply_elevation(incoming, p.x, p.y);
					}
					let bed = complex.modify_elevation(incoming, p.x, p.y);
					let surface = complex
						.surface_at(p.x, p.y)
						.ok_or_else(|| anyhow::anyhow!("dry lake neck"))?;
					assert!(
						surface - bed >= 5.9,
						"seed={world_seed}, point={p:?}, bed={bed}, surface={surface}"
					);
				}
			}
			let supports = lake
				.nodes
				.iter()
				.filter(|n| matches!(n.primitive.footprint, HydroFootprint::Ellipse(_)))
				.count();
			assert!(neck_count >= supports.saturating_sub(1));
		}
	}
	Ok(())
}

#[test]
fn lake_shore_and_island_follow_incoming_relief_inside_support() -> anyhow::Result<()> {
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	let plan =
		DrainageComplexCell::build_plan(owner, 42, &BasinPlanningConfig::default(), |_| 400.0);
	let descriptor = plan
		.features
		.iter()
		.find(|f| f.lake_grade.is_some())
		.ok_or_else(|| anyhow::anyhow!("missing main lake"))?;
	let grade = descriptor
		.lake_grade
		.as_ref()
		.ok_or_else(|| anyhow::anyhow!("missing lake grade"))?;
	let feature = BasinFeatureCell::realize(owner, &plan, descriptor)
		.ok_or_else(|| anyhow::anyhow!("support mismatch"))?;
	let hydro = HydroComplex::new(plan.bounds, 42).with_hydro(feature.nodes.clone());
	let axis = Vec2::from_angle(grade.rotation);
	let side = Vec2::new(-axis.y, axis.x);
	let low = grade.center + side * 1000.0;
	let ridge = grade.center - side * 1000.0;
	let low_in = feature.stamps.apply_elevation(400.0, low.x, low.y);
	let ridge_in = feature.stamps.apply_elevation(550.0, ridge.x, ridge.y);
	assert!((ridge_in - low_in - 150.0).abs() < 0.001, "regional relief must survive lake grading");
	let low_bed = hydro.modify_elevation(low_in, low.x, low.y);
	let ridge_bed = hydro.modify_elevation(ridge_in, ridge.x, ridge.y);
	let water = hydro
		.surface_at(low.x, low.y)
		.ok_or_else(|| anyhow::anyhow!("lake surface missing"))?;
	assert!(low_bed < water - 20.0);
	assert!(ridge_bed > water + 20.0, "original high terrain must remain dry inside water support");
	let outside = descriptor.max_effect_bounds.max + Vec2::splat(1.0);
	assert_eq!(feature.stamps.apply_elevation(500.0, outside.x, outside.y), 500.0);
	Ok(())
}

#[test]
fn lake_coverage_does_not_flood_dry_valley_shoulders() -> anyhow::Result<()> {
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	let mut plan =
		DrainageComplexCell::build_plan(owner, 42, &BasinPlanningConfig::default(), |_| 400.0);
	let lake_descriptor = plan
		.features
		.iter()
		.find(|f| f.lake_grade.is_some())
		.ok_or_else(|| anyhow::anyhow!("missing main lake"))?
		.clone();
	let grade = lake_descriptor
		.lake_grade
		.as_ref()
		.ok_or_else(|| anyhow::anyhow!("missing lake grade"))?;
	let lake_point = plan
		.points
		.iter()
		.find(|p| lake_descriptor.point_keys.contains(&p.key))
		.ok_or_else(|| anyhow::anyhow!("missing lake point"))?;
	let level = lake_point.surface;
	let key = lake_point.key;
	let axis = Vec2::from_angle(grade.rotation);
	let side = Vec2::new(-axis.y, axis.x);
	// Deliberately cross the hidden hydraulic support edge with a broad flat
	// valley. Its floor must remain dry, while the actual river stays connected.
	let path = vec![grade.center + axis * 9000.0, grade.center];
	let mut source = lake_point.clone();
	source.key = terrain_watersheds::BasinPointKey(123);
	source.position = path[0];
	source.radii = Vec2::ZERO;
	source.lake_group = None;
	plan.points.push(source);
	plan.reaches = vec![terrain_watersheds::BasinReach {
		key: 123,
		from: terrain_watersheds::BasinPointKey(123),
		to: key,
		path,
		levels: vec![level; 2],
		channel_half_width: 180.0,
		valley_half_width: 650.0,
		valley_floor_clearance: 12.0,
		grade_falloff: 1000.0,
		depth: 12.0,
		contributing_area: 1.0e8,
	}];
	let river_descriptor = BasinFeature {
		slot: 999,
		body_key: 123,
		kind: BasinFeatureKind::River,
		point_keys: Vec::new(),
		reach_keys: vec![123],
		max_effect_bounds: plan.bounds,
		lake_grade: None,
	};
	let lake = BasinFeatureCell::realize(owner, &plan, &lake_descriptor)
		.ok_or_else(|| anyhow::anyhow!("lake support mismatch"))?;
	let river = BasinFeatureCell::realize(owner, &plan, &river_descriptor)
		.ok_or_else(|| anyhow::anyhow!("river support mismatch"))?;
	let lake_hydro = HydroComplex::new(plan.bounds, 42).with_hydro(lake.nodes.clone());
	let hydro = HydroComplex::new(plan.bounds, 42)
		.with_hydro(lake.nodes.iter().chain(&river.nodes).cloned().collect());
	let incoming = |p: Vec2| {
		river
			.stamps
			.apply_elevation(lake.stamps.apply_elevation(400.0, p.x, p.y), p.x, p.y)
	};
	let mut dry_probes = 0;
	for along in [5900.0, 6100.0, 6300.0, 6400.0] {
		for across in [-550.0, -450.0, 450.0, 550.0] {
			let p = grade.center + axis * along + side * across;
			let baseline = lake.stamps.apply_elevation(400.0, p.x, p.y);
			if baseline <= level + 8.0 || lake_hydro.surface_at(p.x, p.y).is_none() {
				continue;
			}
			dry_probes += 1;
			let bed = hydro.modify_elevation(incoming(p), p.x, p.y);
			assert!(bed > level + 5.0, "flooded dry shoulder: p={p:?}, bed={bed}, level={level}");
		}
	}
	assert!(dry_probes >= 8, "fixture must probe the formerly flooded support arms");
	for i in 0..=90 {
		let p = grade.center + axis * (i as f32 * 100.0);
		let surface = hydro
			.surface_at(p.x, p.y)
			.ok_or_else(|| anyhow::anyhow!("river connection lost"))?;
		assert!(surface - hydro.modify_elevation(incoming(p), p.x, p.y) >= 2.9);
	}
	Ok(())
}

#[test]
fn actual_regional_lakes_have_large_connected_wet_footprints() -> anyhow::Result<()> {
	const SIDE: usize = 32;
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	for world_seed in [42, 71, 127] {
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let mut cx = GenerationContext::new(&storage);
		let graph = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(owner))
			.ok_or_else(|| anyhow::anyhow!("missing regional lake plan"))?;
		let regional = RegionalTerrain::gather(&mut cx, owner)
			.ok_or_else(|| anyhow::anyhow!("missing regional survey"))?;
		let descriptor = graph
			.plan
			.features
			.iter()
			.find(|f| f.lake_grade.is_some())
			.ok_or_else(|| anyhow::anyhow!("missing main lake"))?;
		let grade = descriptor
			.lake_grade
			.as_ref()
			.ok_or_else(|| anyhow::anyhow!("missing main lake grade"))?;
		let main_level = graph
			.plan
			.points
			.iter()
			.find(|p| descriptor.point_keys.contains(&p.key))
			.ok_or_else(|| anyhow::anyhow!("missing main lake point"))?
			.surface;
		let features: Vec<_> = graph
			.plan
			.features
			.iter()
			.map(|f| {
				BasinFeatureCell::realize(owner, &graph.plan, f)
					.ok_or_else(|| anyhow::anyhow!("feature {} support missing", f.slot))
			})
			.collect::<anyhow::Result<_>>()?;
		let hydro = HydroComplex::new(graph.plan.bounds, world_seed)
			.with_hydro(features.iter().flat_map(|f| f.nodes.clone()).collect());
		let axis = Vec2::from_angle(grade.rotation);
		let side = Vec2::new(-axis.y, axis.x);
		let step = Vec2::new(13000.0, 9000.0) / SIDE as f32;
		let mut wet = vec![false; SIDE * SIDE];
		for z in 0..SIDE {
			for x in 0..SIDE {
				let local = Vec2::new(
					(x as f32 + 0.5) * step.x - 6500.0,
					(z as f32 + 0.5) * step.y - 4500.0,
				);
				let p = grade.center + axis * local.x + side * local.y;
				let mut bed = regional.height_at(p.x, p.y);
				for feature in &features {
					bed = feature.stamps.apply_elevation(bed, p.x, p.y);
				}
				bed = hydro.modify_elevation(bed, p.x, p.y);
				wet[z * SIDE + x] = hydro
					.surface_at(p.x, p.y)
					.is_some_and(|level| (level - main_level).abs() < 0.1 && level - bed > 1.0);
			}
		}
		// Four-neighbour connectivity is stricter than diagonal pixel contact.
		// Narrow subpixel necks are separately tested at 101 samples per reach.
		let total_wet = wet.iter().filter(|&&v| v).count();
		let mut seen = vec![false; SIDE * SIDE];
		let mut largest = Vec::new();
		for start in 0..wet.len() {
			if !wet[start] || seen[start] {
				continue;
			}
			let mut component = vec![start];
			seen[start] = true;
			let mut head = 0;
			while head < component.len() {
				let i = component[head];
				head += 1;
				let x = i % SIDE;
				let z = i / SIDE;
				for (dx, dz) in [(-1isize, 0isize), (1, 0), (0, -1), (0, 1)] {
					let nx = x as isize + dx;
					let nz = z as isize + dz;
					if nx < 0 || nz < 0 || nx >= SIDE as isize || nz >= SIDE as isize {
						continue;
					}
					let next = nz as usize * SIDE + nx as usize;
					if wet[next] && !seen[next] {
						seen[next] = true;
						component.push(next);
					}
				}
			}
			if component.len() > largest.len() {
				largest = component;
			}
		}
		let xmin = largest.iter().map(|i| i % SIDE).min().unwrap_or(SIDE);
		let xmax = largest.iter().map(|i| i % SIDE).max().unwrap_or(0);
		let span = (xmax.saturating_sub(xmin) + 1) as f32 * step.x;
		let area = largest.len() as f32 * step.x * step.y / 1.0e6;
		let connected_fraction = largest.len() as f32 / total_wet.max(1) as f32;
		eprintln!("lake seed={world_seed} coarse_grid=32x32 connected_area_km2={area} long_axis_span_m={span} largest_wet_fraction={connected_fraction} reference_height={} reference_level={} retained_relief={}", grade.reference_height, grade.reference_level, grade.retained_relief);
		assert!(area >= 18.0, "seed={world_seed}, connected lake area={area} km²");
		assert!(span >= 8500.0, "seed={world_seed}, lake span={span} m");
		assert!(
			connected_fraction >= 0.85,
			"seed={world_seed}, connected fraction={connected_fraction}"
		);
		assert_eq!(storage.len::<PreWatershedTerrain>(), 0);
		assert_eq!(storage.len::<Terrain>(), 0);
	}
	Ok(())
}

/// Explicit opt-in benchmark, not an in-game timing/logging system.
#[test]
#[ignore = "diagnostic timings; run with --ignored --nocapture"]
fn basin_generation_diagnostic() -> anyhow::Result<()> {
	use std::{hint::black_box, mem::size_of, time::Instant};
	use terrain_watersheds::{BasinFeature, BasinPoint, BasinPointKey, BasinReach};
	let payload_bytes = |p: &BasinPlan| {
		size_of::<BasinPlan>()
			+ p.points.capacity() * size_of::<BasinPoint>()
			+ p.reaches.capacity() * size_of::<BasinReach>()
			+ p.features.capacity() * size_of::<BasinFeature>()
			+ p.candidate_outlets.capacity() * size_of::<BasinPointKey>()
			+ p.reaches
				.iter()
				.map(|r| {
					r.path.capacity() * size_of::<Vec2>() + r.levels.capacity() * size_of::<f32>()
				})
				.sum::<usize>()
			+ p.features
				.iter()
				.map(|f| {
					f.point_keys.capacity() * size_of::<BasinPointKey>()
						+ f.reach_keys.capacity() * size_of::<u64>()
				})
				.sum::<usize>()
	};
	let cell = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	for world_seed in [42, 71, 127] {
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let mut cx = GenerationContext::new(&storage);
		let start = Instant::now();
		let graph = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(cell))
			.ok_or_else(|| anyhow::anyhow!("diagnostic plan missing"))?;
		let cold = start.elapsed();
		let stores = storage.store_sizes();
		let start = Instant::now();
		for _ in 0..10_000 {
			black_box(cx.get_or_generate::<DrainageComplexCell>(Id::from_cell(cell)));
		}
		let warm_ns = start.elapsed().as_nanos() / 10_000;
		let proposals = cx
			.get_or_generate_all_in::<BasinCell>(cell)
			.ok_or_else(|| anyhow::anyhow!("diagnostic proposals missing"))?;
		let retained = payload_bytes(&graph.plan)
			+ proposals.iter().map(|p| payload_bytes(&p.plan)).sum::<usize>();
		let start = Instant::now();
		let features = cx
			.get_or_generate_all_in::<BasinFeatureCell>(cell)
			.ok_or_else(|| anyhow::anyhow!("diagnostic features missing"))?;
		let realize = start.elapsed();
		let regional = RegionalTerrain::gather(&mut cx, cell)
			.ok_or_else(|| anyhow::anyhow!("diagnostic regional survey missing"))?;
		let queries = std::cell::Cell::new(0usize);
		let pure = DrainageComplexCell::build_plan(
			cell,
			world_seed,
			&BasinPlanningConfig::default(),
			|p| {
				queries.set(queries.get() + 1);
				regional.height_at(p.x, p.y)
			},
		);
		assert_eq!(format!("{:?}", pure), format!("{:?}", graph.plan));
		let max_turn = graph
			.plan
			.reaches
			.iter()
			.flat_map(|r| r.path.windows(3))
			.map(|p| {
				let a = (p[1] - p[0]).normalize_or_zero();
				let b = (p[2] - p[1]).normalize_or_zero();
				a.dot(b).clamp(-1.0, 1.0).acos().to_degrees()
			})
			.fold(0.0, f32::max);
		let shoulder_min =
			graph.plan.reaches.iter().map(|r| r.grade_falloff).fold(f32::INFINITY, f32::min);
		let shoulder_max = graph.plan.reaches.iter().map(|r| r.grade_falloff).fold(0.0, f32::max);
		let nodes: Vec<_> = features.iter().flat_map(|f| f.nodes.clone()).collect();
		let node_shallow_bytes = features
			.iter()
			.map(|f| f.nodes.capacity() * size_of::<HydroNode>())
			.sum::<usize>();
		let complex = HydroComplex::new(graph.plan.bounds, world_seed).with_hydro(nodes);
		let start = Instant::now();
		let mut checksum = 0.0_f64;
		let mut max_contributors = 0;
		for z in 0..128 {
			for x in 0..128 {
				let p = Vec2::new((x as f32 + 0.5) * 320.0, (z as f32 + 0.5) * 320.0);
				let mut height = 400.0;
				for f in &features {
					if bounds2(f.cell).contains(p) {
						height = f.stamps.apply_elevation(height, p.x, p.y);
					}
				}
				checksum += f64::from(black_box(complex.modify_elevation(height, p.x, p.y)));
				max_contributors = max_contributors.max(complex.nodes_intersecting(p).len());
			}
		}
		let sample_ns = start.elapsed().as_nanos() / 16_384;
		assert_eq!(storage.len::<PreWatershedTerrain>(), 0);
		assert_eq!(storage.len::<Terrain>(), 0);
		eprintln!("basin seed={world_seed} cold_us={} warm_lookup_ns={warm_ns} realize_us={} sample_grade_hydro_ns={sample_ns} points={} reaches={} features={} hydro_nodes={} max_local_contributors={max_contributors} plan_and_proposal_capacity_bytes={retained} hydro_node_shallow_capacity_bytes={node_shallow_bytes} fine_cells=0 checksum={checksum}",
			cold.as_micros(),realize.as_micros(),graph.plan.points.len(),graph.plan.reaches.len(),features.len(),complex.hydrology.len());
		eprintln!("basin seed={world_seed} cold_stores={stores:?}");
		eprintln!("basin seed={world_seed} coarse_height_queries={} max_path_turn_degrees={max_turn} grade_falloff_min={shoulder_min} grade_falloff_max={shoulder_max}",queries.get());
	}
	Ok(())
}
