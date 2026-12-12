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
			if lake
				.nodes
				.iter()
				.filter(|n| matches!(n.primitive.footprint, HydroFootprint::Ellipse(_)))
				.count() > 1
			{
				assert!(neck_count >= 6);
			}
		}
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
	for world_seed in [42, 71] {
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
	}
	Ok(())
}
