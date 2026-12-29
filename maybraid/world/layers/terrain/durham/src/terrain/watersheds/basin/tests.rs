use crate::terrain::host::{mesh_assets, TerrainCoverage};
use crate::terrain::watersheds::basin::*;
use crate::terrain::{
	PreWatershedTerrain, Terrain, TerrainCellLayout, TerrainConfig, TerrainMeshAssets,
	TerrainStampConfigs,
};
use lod::hcsg::{universal_bounds, HcsgStorage};
use terrain_stamps::{PolylineRegion, Region2D, RegionPolylineGradingModulation};
use terrain_watersheds::{BasinPlanningConfig, HydroComplex, HydroParams};

fn regional_lake_fixture() -> BasinPlanningConfig {
	// Tests of a particular lake recipe request the reference-scale basin.
	BasinPlanningConfig { hierarchical: false, ..Default::default() }
}

fn seed(storage: &HcsgStorage, world_seed: u32) {
	seed_with_config(storage, world_seed, BasinPlanningConfig::default());
}
fn seed_with_config(storage: &HcsgStorage, world_seed: u32, basin: BasinPlanningConfig) {
	storage.seed(TerrainStampConfigs::from_world_seed(world_seed), universal_bounds());
	storage.seed(
		WatershedConfigs { basin, ..WatershedConfigs::default() }.with_seed(world_seed),
		universal_bounds(),
	);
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
	let cell = DrainageLayout::owner(&BasinPlanningConfig::default(), 127, Vec2::new(-1.0, 1.0));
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
	let plan = DrainageComplexCell::build_plan(owner, 42, &regional_lake_fixture(), |_| 400.0);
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
	// Vary the incoming height at one location. Opposite sides can have
	// different planned depths. Probe the actual basin floor away from
	// sediment deposits, the axial trough and protected necks.
	let probe = (0..32)
		.map(|i| {
			let angle = i as f32 * std::f32::consts::TAU / 32.0;
			grade.center + (axis * angle.sin() + side * angle.cos()) * 1600.0
		})
		.find(|p| {
			grade.bed_features.iter().all(|bed| {
				terrain_stamps::closest_on_polyline(&bed.path, *p).distance
					> bed.half_width + bed.falloff
			}) && feature.nodes.iter().all(|n| {
				!matches!(n.primitive.footprint, HydroFootprint::Reach(_)) || n.phi(*p) > 0.0
			})
		})
		.ok_or_else(|| anyhow::anyhow!("no uncovered ridge probe"))?;
	let low_in = feature.stamps.apply_elevation(400.0, probe.x, probe.y);
	let ridge_in = feature.stamps.apply_elevation(550.0, probe.x, probe.y);
	assert!((ridge_in - low_in - 150.0).abs() < 0.001, "regional relief must survive lake grading");
	let low_bed = hydro.modify_elevation(low_in, probe.x, probe.y);
	let ridge_bed = hydro.modify_elevation(ridge_in, probe.x, probe.y);
	let water = hydro
		.surface_at(probe.x, probe.y)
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
	let mut plan = DrainageComplexCell::build_plan(owner, 42, &regional_lake_fixture(), |_| 400.0);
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
		sediment: 0.5,
		key: 123,
		from: terrain_watersheds::BasinPointKey(123),
		to: key,
		valley_path: path.clone(),
		valley_levels: vec![level; 2],
		valley_reference: vec![400.0; 2],
		channel_bends: Vec::new(),
		path,
		levels: vec![level; 2],
		terrain_reference: vec![400.0; 2],
		channel_half_width: 180.0,
		valley_half_width: 650.0,
		valley_floor_clearance: 12.0,
		valley_side_slope: 1.45,
		valley_sections: Vec::new(),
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
	// The lowland survey can now move the outer arm along this transect.
	for along in (4000..8500).step_by(50).map(|d| d as f32) {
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
fn meanders_are_reserved_for_gentle_unconfined_routes() {
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	let config = BasinPlanningConfig::default();
	let gentle = DrainageComplexCell::build_plan(owner, 42, &config, |_| 400.0);
	let steep = DrainageComplexCell::build_plan(owner, 42, &config, |p| p.x * 0.15);
	assert!(gentle.is_valid() && steep.is_valid());
	let ratios = |plan: &BasinPlan, steep_only: bool| {
		plan.reaches
			.iter()
			.filter_map(|r| {
				let chord = r.path[0].distance(*r.path.last().unwrap_or(&r.path[0]));
				if chord < 1500.0 {
					return None;
				}
				let slope = (r.terrain_reference[0]
					- r.terrain_reference.last().copied().unwrap_or(0.0))
				.abs() / chord;
				if steep_only && slope < 0.05 {
					return None;
				}
				let length: f32 = r.path.windows(2).map(|p| p[0].distance(p[1])).sum();
				Some(length / chord)
			})
			.collect::<Vec<_>>()
	};
	let low = ratios(&gentle, false);
	let high = ratios(&steep, true);
	assert!(!low.is_empty() && !high.is_empty());
	let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len() as f32;
	assert!(mean(&low) > 1.025, "gentle mean sinuosity={}", mean(&low));
	assert!(mean(&low) > mean(&high) + 0.01, "gentle={} steep={}", mean(&low), mean(&high));
	assert!(mean(&high) < 1.07, "steep thalwegs should not be forced into meanders");
}

#[test]
fn submerged_trough_preserves_dry_ridges_and_shallow_transition() {
	let trough = terrain_watersheds::basin::BasinBedFeature {
		path: vec![Vec2::new(-1000.0, 0.0), Vec2::new(1000.0, 0.0)],
		reference: vec![-80.0; 2],
		head_level: -240.0,
		level: -240.0,
		water_level: 0.0,
		half_width: 180.0,
		falloff: 520.0,
		shelf: false,
	}
	.modulation();
	for across in [0.0, 140.0, 300.0, 699.0] {
		for incoming in [0.0, 5.0, 20.0, 80.0] {
			assert_eq!(trough.modify_elevation(incoming, 0.0, across), incoming);
		}
	}
	let edge = trough.modify_elevation(-0.001, 0.0, 300.0);
	assert!((edge + 0.001).abs() < 0.001, "dry-to-wet gate must fade smoothly");
	assert!(trough.modify_elevation(-80.0, 0.0, 0.0) < -200.0);
	assert_eq!(trough.modify_elevation(-80.0, 0.0, 701.0), -80.0);
}

#[test]
fn broad_valley_grade_retains_detail_without_flooding_dry_floor() {
	let path = vec![Vec2::new(-1000.0, 0.0), Vec2::new(1000.0, 0.0)];
	let grade = terrain_stamps::RegionPolylineGradingModulation::new(
		terrain_stamps::Region2D::Polyline(terrain_stamps::PolylineRegion::new(
			path.clone(),
			300.0,
		)),
		path,
		vec![12.0; 2],
		0.0,
		1000.0,
	)
	.with_retained_relief(vec![100.0; 2], 0.45, Vec2::new(-8.0, 24.0))
	.depression_only();
	let low = grade.modify_elevation(100.0, 0.0, 0.0);
	let detail = grade.modify_elevation(110.0, 0.0, 0.0);
	assert!((detail - low - 4.5).abs() < 0.001);
	assert!(grade.modify_elevation(20.0, 0.0, 0.0) >= 4.0);
	assert_eq!(grade.modify_elevation(-10.0, 0.0, 0.0), -10.0);
}

#[test]
fn overlapping_valley_shoulders_preserve_a_high_crest_and_wet_channels() -> anyhow::Result<()> {
	let bounds = Bounds2::from_xz(-6000.0, -6000.0, 6000.0, 6000.0);
	let water = -300.0;
	let mut grades = Vec::new();
	let mut nodes = Vec::new();
	for x in [-1300.0, 1300.0] {
		let path = vec![Vec2::new(x, -3000.0), Vec2::new(x, 3000.0)];
		grades.push(
			RegionPolylineGradingModulation::new(
				Region2D::Polyline(PolylineRegion::new(path.clone(), 200.0)),
				path.clone(),
				vec![water + 12.0; 2],
				0.0,
				2560.0,
			)
			.with_cross_slope(1.45)
			.depression_only(),
		);
		nodes.extend(
			nodes_from_polyline(&path, &[water; 2], 80.0, 8.0, &HydroParams::default(), 0.0, None)
				.into_iter()
				.map(|n| n.with_body_key(1).with_reserved_clearance(3.0)),
		);
	}
	let hydro = HydroComplex::new(bounds, 42).with_hydro(nodes);
	for reverse in [false, true] {
		let mut crest = 1300.0;
		for i in if reverse { [1, 0] } else { [0, 1] } {
			crest = grades[i].modify_elevation(crest, 0.0, 0.0);
		}
		assert_eq!(
			crest, 1300.0,
			"overlapping distant shoulders must not compound broad flat-floor cuts"
		);
	}
	let shoulder = grades[0].modify_elevation(1300.0, -900.0, 0.0);
	assert!(shoulder > water + 12.0 && shoulder < 1300.0);
	for x in [-1300.0, 1300.0] {
		for i in 0..=20 {
			let z = -2800.0 + i as f32 * 280.0;
			let mut incoming = 1300.0;
			for grade in &grades {
				incoming = grade.modify_elevation(incoming, x, z);
			}
			assert!(incoming >= water + 11.999);
			let surface =
				hydro.surface_at(x, z).ok_or_else(|| anyhow::anyhow!("channel disconnected"))?;
			assert!(surface - hydro.modify_elevation(incoming, x, z) >= 2.9);
		}
	}
	assert_eq!(grades[0].modify_elevation(77.0, 5000.0, 0.0), 77.0);
	Ok(())
}

#[test]
fn composed_regional_drainage_preserves_off_channel_summit() -> anyhow::Result<()> {
	let owner = DrainageLayout::owner(&BasinPlanningConfig::default(), 256, Vec2::ONE);
	let storage = HcsgStorage::default();
	seed(&storage, 256);
	let mut cx = GenerationContext::new(&storage);
	let graph = cx
		.get_or_generate::<DrainageComplexCell>(Id::from_cell(owner))
		.ok_or_else(|| anyhow::anyhow!("missing drainage graph"))?;
	let regional = RegionalTerrain::gather(&mut cx, owner)
		.ok_or_else(|| anyhow::anyhow!("missing regional evaluator"))?;
	let features: Vec<_> = graph
		.plan
		.features
		.iter()
		.map(|f| {
			BasinFeatureCell::realize(owner, &graph.plan, f)
				.ok_or_else(|| anyhow::anyhow!("feature support mismatch"))
		})
		.collect::<anyhow::Result<_>>()?;
	let hydro = HydroComplex::new(graph.plan.bounds, 256)
		.with_hydro(features.iter().flat_map(|f| f.nodes.clone()).collect());
	// Inspect a real summit away from the floor. The old fixed coordinate
	// assumed that every world had a north-south range on its western side.
	let p = regional
		.regions
		.iter()
		.flat_map(|r| r.stamps.spine.iter().copied())
		.filter(|&p| {
			graph.plan.bounds.contains(p)
				&& graph.plan.reaches.iter().all(|r| r.valley_grading().floor_distance(p) > 1000.0)
		})
		.max_by(|a, b| regional.height_at(a.x, a.y).total_cmp(&regional.height_at(b.x, b.y)))
		.ok_or_else(|| anyhow::anyhow!("missing off-channel summit"))?;
	let original = regional.height_at(p.x, p.y);
	let nearest = graph
		.plan
		.reaches
		.iter()
		.map(|r| r.valley_grading().floor_distance(p))
		.fold(f32::INFINITY, f32::min);
	assert!(
		original > 1000.0 && nearest > 1000.0,
		"fixture must be a high crest outside inner valley floors, original={original} distance={nearest}"
	);
	let mut graded = original;
	for feature in &features {
		graded = feature.stamps.apply_elevation(graded, p.x, p.y);
	}
	let final_bed = hydro.modify_elevation(graded, p.x, p.y);
	eprintln!("crest-retention seed=256 point={p:?} regional={original} graded={graded} final_major_hydro={final_bed} distance_outside_valley_floor={nearest}");
	assert!(
		final_bed >= original * 0.85,
		"distant overlapping river grades erased summit: {original} -> {final_bed}"
	);
	assert!(final_bed <= original + 0.001, "side profile must never raise an artificial ridge");
	assert_eq!(storage.len::<PreWatershedTerrain>(), 0);
	assert_eq!(storage.len::<Terrain>(), 0);
	Ok(())
}

#[test]
fn actual_regional_lakes_have_large_connected_wet_footprints() -> anyhow::Result<()> {
	const SIDE: usize = 32;
	let owner = OffsetControllerGrid::new(40_960.0, Vec2::ZERO).cell_bounds(0, 0);
	for world_seed in [42, 71, 127, 256] {
		let storage = HcsgStorage::default();
		seed_with_config(&storage, world_seed, regional_lake_fixture());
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
		let mut depths = Vec::new();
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
				if wet[z * SIDE + x] {
					depths.push(main_level - bed);
				}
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
		depths.sort_by(f32::total_cmp);
		let q = |fraction: f32| {
			depths
				.get(((depths.len().saturating_sub(1)) as f32 * fraction) as usize)
				.copied()
				.unwrap_or(0.0)
		};
		let shallow = depths.iter().filter(|&&d| d < 30.0).count();
		let medium = depths.iter().filter(|&&d| (30.0..150.0).contains(&d)).count();
		let deep = depths.iter().filter(|&&d| d >= 150.0).count();
		let sample_depth = |p: Vec2| {
			let mut bed = regional.height_at(p.x, p.y);
			for f in &features {
				bed = f.stamps.apply_elevation(bed, p.x, p.y);
			}
			main_level - hydro.modify_elevation(bed, p.x, p.y)
		};
		let mut shelf_runs = Vec::new();
		for shelf in grade.bed_features.iter().filter(|b| b.shelf) {
			let mut longest = 0;
			let mut run = 0;
			for segment in shelf.path.windows(2) {
				for i in 0..=10 {
					let depth = sample_depth(segment[0].lerp(segment[1], i as f32 / 10.0));
					if (2.5..35.0).contains(&depth) {
						run += 1;
						longest = longest.max(run);
					} else {
						run = 0;
					}
				}
			}
			shelf_runs.push(longest);
			eprintln!("lake-shelf seed={world_seed} start={:?} end={:?} bed_level={} water_level={} half_width={}",shelf.path.first(),shelf.path.last(),shelf.level,shelf.water_level,shelf.half_width);
		}
		let mut gentle = Vec::new();
		let mut steep = Vec::new();
		for reach in &graph.plan.reaches {
			let chord =
				reach.path[0].distance(*reach.path.last().unwrap_or(&reach.path[0])).max(1.0);
			let length: f32 = reach.path.windows(2).map(|p| p[0].distance(p[1])).sum();
			let slope = (reach.terrain_reference[0]
				- reach.terrain_reference.last().copied().unwrap_or(0.0))
			.abs() / chord;
			if slope < 0.006 {
				gentle.push(length / chord);
			} else if slope >= 0.012 {
				steep.push(length / chord);
			}
		}
		let mean = |v: &[f32]| v.iter().sum::<f32>() / v.len().max(1) as f32;
		eprintln!("lake-detail seed={world_seed} depth_q10={} depth_q50={} depth_q90={} shallow_samples={shallow} medium_samples={medium} deep_samples={deep} shelf_contiguous_probes={shelf_runs:?} gentle_reaches={} gentle_mean_sinuosity={} steep_reaches={} steep_mean_sinuosity={}",q(0.1),q(0.5),q(0.9),gentle.len(),mean(&gentle),steep.len(),mean(&steep));
		assert!(q(0.9) - q(0.1) >= 50.0, "seed={world_seed}, insufficient bathymetric depth range");
		assert!(
			shallow >= 5 && medium >= 5 && deep >= 5,
			"seed={world_seed}, missing shelf/medium/deep water"
		);
		assert!(
			shelf_runs.iter().any(|&n| n >= 5),
			"seed={world_seed}, no contiguous shallow inlet shelf"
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
					(r.path.capacity() + r.valley_path.capacity()) * size_of::<Vec2>()
						+ (r.levels.capacity()
							+ r.terrain_reference.capacity()
							+ r.valley_levels.capacity()
							+ r.valley_reference.capacity())
							* size_of::<f32>()
						+ r.valley_sections.capacity()
							* size_of::<terrain_stamps::PolylineCrossSection>()
						+ r.channel_bends.capacity()
							* size_of::<terrain_watersheds::basin::routing::ChannelBend>()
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
	for world_seed in [42, 71, 127, 256] {
		let cell = DrainageLayout::owner(&BasinPlanningConfig::default(), world_seed, Vec2::ONE);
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
				let p = graph.plan.bounds.min
					+ (Vec2::new(x as f32, z as f32) + Vec2::splat(0.5))
						* graph.plan.bounds.extent()
						/ 128.0;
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

mod channel_metrics;
mod shore_scan;

#[test]
fn split_spillway_stays_below_its_source_lake() -> anyhow::Result<()> {
	// This lake drains through a tributary junction before the terminal pool.
	// The longer routed outlet cannot sustain the target grade throughout.
	let storage = HcsgStorage::default();
	seed(&storage, 50);
	let owner = DrainageLayout::owner(&BasinPlanningConfig::default(), 50, Vec2::ONE);
	let mut cx = GenerationContext::new(&storage);
	let graph = cx
		.get_or_generate::<DrainageComplexCell>(Id::from_cell(owner))
		.ok_or_else(|| anyhow::anyhow!("invalid outlet graph"))?;
	let point = |key| graph.plan.points.iter().find(|p| p.key == key);
	let mut split = false;
	for reach in &graph.plan.reaches {
		let from = point(reach.from).ok_or_else(|| anyhow::anyhow!("missing source"))?;
		let to = point(reach.to).ok_or_else(|| anyhow::anyhow!("missing receiver"))?;
		if from.lake_group.is_some() && to.lake_group.is_none() {
			split = true;
			assert!(from.surface > to.surface);
			assert!(reach.levels.windows(2).all(|pair| pair[0] >= pair[1]));
		}
	}
	assert!(split);
	Ok(())
}

#[test]
fn parent_network_connects_subbasins_and_publishes_only_local_features() -> anyhow::Result<()> {
	let config = BasinPlanningConfig::default();
	let mut lake_free = false;
	let mut inland_sea = false;
	let mut connected_lakes = false;
	for world_seed in [42, 71, 3] {
		let cell = DrainageLayout::owner(&config, world_seed, Vec2::ONE);
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let mut cx = GenerationContext::new(&storage);
		let graph = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(cell))
			.ok_or_else(|| anyhow::anyhow!("missing owner {world_seed}"))?;
		let plan = &graph.plan;
		assert!(plan.is_valid() && !plan.reaches.is_empty());
		let points: std::collections::BTreeMap<_, _> =
			plan.points.iter().map(|p| (p.key, p)).collect();
		let flows: std::collections::BTreeMap<_, _> =
			plan.reaches.iter().map(|r| (r.from, r.to)).collect();
		let regions = |key| (points[&key].position / config.complex_size()).floor();
		assert!(flows.iter().any(|(&from, &to)| regions(from) != regions(to)));
		let outlet = plan.candidate_outlets[0];
		let catchment = plan.bounds.extent().x * plan.bounds.extent().y;
		assert!((points[&outlet].contributing_area / catchment - 1.0).abs() < 1e-6);
		for reach in &plan.reaches {
			assert!((0.0..=1.0).contains(&reach.sediment));
			let mut end = reach.from;
			let mut lakes = std::collections::BTreeSet::new();
			while let Some(&next) = flows.get(&end) {
				if let Some(key) = points[&end].lake_group {
					lakes.insert(key);
				}
				assert!(points[&end].surface >= points[&next].surface);
				end = next;
			}
			assert_eq!(end, outlet);
			connected_lakes |= lakes.len() >= 2;
		}
		lake_free |= plan.features.iter().all(|f| f.kind != BasinFeatureKind::Lake);
		for f in &plan.features {
			if f.kind != BasinFeatureKind::Lake {
				continue;
			}
			let level = points[&f.point_keys[0]].surface;
			assert!(f.point_keys.iter().all(|k| points[k].surface == level));
			// The radial connections are protected wet lines even across a
			// regional boundary. Measure their span, not the padded AABB.
			for a in &f.point_keys {
				for b in &f.point_keys {
					inland_sea |= points[a].position.distance(points[b].position)
						> config.complex_size() * 0.5;
				}
			}
		}
		for r in plan.reaches.iter().step_by(7) {
			let p = r.path[r.path.len() / 2];
			let query = Bounds2 { min: p - Vec2::splat(100.0), max: p + Vec2::splat(100.0) };
			let expected: Vec<_> = plan
				.features
				.iter()
				.enumerate()
				.filter(|(_, f)| {
					f.max_effect_bounds.min.cmple(query.max).all()
						&& f.max_effect_bounds.max.cmpge(query.min).all()
				})
				.map(|(i, _)| i)
				.collect();
			let candidates = graph.index.candidates(plan, query);
			assert!(expected.iter().all(|i| candidates.contains(i)));
			assert!(candidates.len() < plan.features.len());
		}
		assert_eq!(storage.len::<Terrain>(), 0);
	}
	assert!(lake_free && inland_sea && connected_lakes);
	Ok(())
}

#[test]
fn discovery_crossing_follows_the_valley_and_bends_on_long_runs() -> anyhow::Result<()> {
	// Discovery seeds the stamps and watershed independently. Using the
	// same seed for both misses the elevated crossing in #1741.
	let watersheds = WatershedConfigs::default();
	let owner = DrainageLayout::owner(&watersheds.basin, watersheds.seed, Vec2::ONE);
	let field = RegionalTerrain::from_config(
		&TerrainConfig::new(42),
		&TerrainStampConfigs::default(),
		owner,
	);
	let ground = |p: Vec2| field.height_at(p.x, p.y);
	let plan = DrainageComplexCell::build_plan(owner, watersheds.seed, &watersheds.basin, ground);
	assert!(plan.is_valid());
	let reach = plan
		.reaches
		.iter()
		.find(|r| r.path[0].distance(Vec2::new(3929.34, 15097.17)) < 1.0)
		.ok_or_else(|| anyhow::anyhow!("missing Discovery trunk"))?;
	let sample = |reach: &terrain_watersheds::BasinReach, x: f32| {
		let (i, pair) = reach
			.path
			.windows(2)
			.enumerate()
			.find(|(_, w)| w[0].x <= x && w[1].x >= x)
			.expect("trunk spans the crossing");
		let t = (x - pair[0].x) / (pair[1].x - pair[0].x);
		let level = reach.levels[i] + (reach.levels[i + 1] - reach.levels[i]) * t;
		(pair[0].lerp(pair[1], t), level)
	};
	// A fixed chord is compared against the actual channel, independent
	// of how many tessellation vertices were used to draw it.
	for (start, end) in [(20709, 21916), (21916, 24062)] {
		let a = sample(reach, start as f32).0;
		let axis = (sample(reach, end as f32).0 - a).normalize();
		let mut excursion = 0.0f32;
		for x in (start..end).step_by(10) {
			let (p, level) = sample(reach, x as f32);
			assert!(level <= ground(p), "unsupported water at {p:?}");
			excursion = excursion.max(axis.perp_dot(p - a).abs());
		}
		assert!(excursion > reach.channel_half_width * 0.5, "only {excursion} m of lateral travel");
	}
	// The long straight visible down the canyon can be hidden by bends
	// elsewhere in the larger windows. Check both sides of its own chord.
	let a = sample(reach, 22052.0).0;
	let axis = (sample(reach, 23024.0).0 - a).normalize();
	let mut sides = Vec2::ZERO;
	for x in (22052..23024).step_by(10) {
		let cross = axis.perp_dot(sample(reach, x as f32).0 - a);
		sides = sides.max(Vec2::new(cross, -cross));
	}
	assert!(sides.min_element() > 0.3 * reach.channel_half_width, "excursions {sides:?}");
	// The second overlook lies on an equal-discharge inlet. Its native
	// ground is high, but the adjacent trunk excavates a much lower valley.
	let inlet = plan
		.reaches
		.iter()
		.find(|r| r.to == reach.to && r.key != reach.key)
		.ok_or_else(|| anyhow::anyhow!("missing second inlet"))?;
	assert_eq!(inlet.contributing_area, reach.contributing_area);
	let valley = reach.valley_grading();
	for x in (37400..38000).step_by(10) {
		let (p, level) = sample(inlet, x as f32);
		let floor = valley.modify_elevation(ground(p), p.x, p.y);
		assert!(level <= floor, "inlet above shared valley at {p:?}: {level} > {floor}");
	}

	Ok(())
}

#[test]
fn tributary_descends_at_the_trunk_valley_wall() -> anyhow::Result<()> {
	// Seed 71 used to carry this stream about 140 m above the floodplain
	// for more than two kilometres before it descended to the confluence.
	let world_seed = 71;
	let config = BasinPlanningConfig::default();
	let owner = DrainageLayout::owner(&config, world_seed, Vec2::ONE);
	let field = RegionalTerrain::from_config(
		&TerrainConfig::new(world_seed),
		&TerrainStampConfigs::from_world_seed(world_seed),
		owner,
	);
	let plan =
		DrainageComplexCell::build_plan(owner, world_seed, &config, |p| field.height_at(p.x, p.y));
	assert!(plan.is_valid());
	let junction = Vec2::new(25139.0, 74712.0);
	let mut branches: Vec<_> = plan
		.reaches
		.iter()
		.filter(|r| r.path.last().is_some_and(|p| p.distance(junction) < 1.0))
		.collect();
	branches.sort_by(|a, b| a.contributing_area.total_cmp(&b.contributing_area));
	let [stream, trunk] = branches.as_slice() else {
		anyhow::bail!("expected two branches at the northern junction")
	};
	let floor = trunk.valley_grading();
	let mut samples = 0;
	for (&p, &level) in stream.path.iter().zip(&stream.levels) {
		if (71_600.0..73_600.0).contains(&p.y) {
			let ground = floor.modify_elevation(field.height_at(p.x, p.y), p.x, p.y);
			assert!(level <= ground, "perched water at {p:?}: {level} above {ground}");
			samples += 1;
		}
	}
	assert!(samples > 0);
	assert!(plan.falls.iter().any(|site| site.reach_key == stream.key
		&& site.upstream_lip.y < 71_600.0
		&& site.drop_height() > stream.channel_half_width));
	Ok(())
}

#[test]
fn island_networks_drain_to_the_parent_across_streaming_cells() -> anyhow::Result<()> {
	use crate::terrain::watersheds::HydroComplexCell;
	let mut branching = false;
	let mut pond = false;
	for world_seed in [71, 1] {
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let owner = DrainageLayout::owner(&BasinPlanningConfig::default(), world_seed, Vec2::ONE);
		let mut cx = GenerationContext::new(&storage);
		let graph = cx
			.get_or_generate::<DrainageComplexCell>(Id::from_cell(owner))
			.ok_or_else(|| anyhow::anyhow!("missing drainage plan"))?;
		let layout = cx
			.get_or_generate::<TerrainCellLayout>(Id::Universal)
			.ok_or_else(|| anyhow::anyhow!("missing terrain layout"))?;
		assert_eq!(storage.len::<Terrain>(), 0);
		assert!(graph
			.plan
			.features
			.iter()
			.any(|f| f.lake_grade.as_ref().is_some_and(|g| !g.catchments.is_empty())));
		for feature in &graph.plan.features {
			for child in feature.lake_grade.iter().flat_map(|g| &g.catchments) {
				let sea = graph
					.plan
					.points
					.iter()
					.find(|p| p.lake_group == Some(feature.body_key))
					.ok_or_else(|| anyhow::anyhow!("missing parent lake"))?
					.surface;
				// A local depression on the southern arm of this island
				// used to carry an elevated stream over an open cove.
				let cove = Vec2::new(49863.0, 37174.0);
				if world_seed == 1 && child.points.iter().any(|p| p.position.distance(cove) < 500.0)
				{
					let id = Id::from_cell(layout.fine_cell_bounds_containing(cove.x, cove.y));
					let hydro = cx.get_or_generate::<HydroComplexCell>(id).unwrap();
					assert_eq!(hydro.complex.surface_at(cove.x, cove.y), Some(sea));
				}
				assert!(child.is_valid());
				for point in &child.points {
					if child.candidate_outlets.contains(&point.key) {
						assert_eq!(point.surface, sea);
					}
					if point.lake_group.is_some() {
						pond = true;
					}
					let incoming = child.reaches.iter().filter(|r| r.to == point.key);
					branching |= incoming.clone().count() > 1;
					let total: f32 = incoming.map(|r| r.contributing_area).sum();
					assert!(point.contributing_area >= total - 0.1);
					if child.candidate_outlets.contains(&point.key) {
						assert!((point.contributing_area - total).abs() < 0.1);
					}
				}
				for stream in &child.reaches {
					let mut previous = f32::INFINITY;
					for (i, w) in stream.path.windows(2).enumerate() {
						for t in [0.0, 0.5, 1.0] {
							let p = w[0].lerp(w[1], t);
							let id = Id::from_cell(layout.fine_cell_bounds_containing(p.x, p.y));
							let terrain = cx
								.get_or_generate::<Terrain>(id)
								.ok_or_else(|| anyhow::anyhow!("missing terrain"))?;
							let hydro = cx
								.get_or_generate::<HydroComplexCell>(id)
								.ok_or_else(|| anyhow::anyhow!("missing hydro"))?;
							let surface = hydro
								.complex
								.surface_at(p.x, p.y)
								.ok_or_else(|| anyhow::anyhow!("missing stream"))?;
							let bed =
								terrain.sdf.terrain().height_at_with_all_modulations(p.x, p.y);
							let expected = stream.levels[i].lerp(stream.levels[i + 1], t);
							assert!(
								surface <= previous + 0.02
									&& (surface - expected).abs() < 0.02
									&& surface - bed > 1.0 && (surface < sea + 3.0
									|| surface - bed < 15.0),
								"seed={world_seed} island channel at {p:?} bed={bed} \
								 surface={surface} expected={expected} previous={previous}"
							);
							previous = surface;
						}
					}
				}
			}
		}
	}
	assert!(branching && pond);
	Ok(())
}
mod river_scale;
