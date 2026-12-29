use crate::terrain::host::{mesh_assets, TerrainCoverage};
use crate::terrain::regional::*;
use crate::terrain::{PreWatershedTerrain, Terrain, TerrainCellLayout, TerrainMeshAssets};
use lod::hcsg::{universal_bounds, HcsgStorage};

fn bounds(x: f32, z: f32, width: f32) -> Aabb3d {
	Aabb3d::from_min_max(Vec3::new(x, -2000.0, z), Vec3::new(x + width, 2000.0, z + width))
}

fn seed(storage: &HcsgStorage, world_seed: u32) {
	storage.seed(TerrainStampConfigs::from_world_seed(world_seed), universal_bounds());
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
fn regional_support_is_exactly_identity_outside_and_at_allocation_edge() {
	let field = TerrainCharacterField::new(42);
	let cell = RegionalLandformLayout::from_character(field).grid.cell_bounds(-1, 0);
	let region = RegionalLandformCell::from_config(cell, field, 500.0);
	for p in [
		Vec2::new(cell.min.x - 1.0, 17000.0),
		Vec2::new(cell.max.x, 17000.0),
		Vec2::new(-20000.0, cell.max.z),
		Vec2::new(-20000.0, cell.min.z),
	] {
		assert_eq!(region.stamps.apply_elevation(123.0, p.x, p.y), 123.0);
	}
}

#[test]
fn survey_matches_composition_and_all_stream_ring_domains() {
	let config = TerrainConfig::new(42);
	let stamps = TerrainStampConfigs::from_world_seed(42);
	for p in
		[Vec2::new(10240.0, 16000.0), Vec2::new(28000.0, 29000.0), Vec2::new(-40960.0, -18000.0)]
	{
		let mut heights = Vec::new();
		for size in [160.0, 320.0, 640.0] {
			for left in [true, false] {
				let region = RegionalTerrain::from_config(
					&config,
					&stamps,
					bounds(p.x - if left { size } else { 0.0 }, p.y - size * 0.5, size),
				);
				let ops: Vec<_> =
					region.regions.iter().flat_map(|r| r.stamps.modulations.clone()).collect();
				let composed = PreWatershedTerrain::compose_sdf(&region.base, &ops);
				let height = region.height_at(p.x, p.y);
				assert_eq!(height, composed.terrain().height_at_with_all_modulations(p.x, p.y));
				heights.push(height);
			}
		}
		assert!(heights.windows(2).all(|pair| pair[0] == pair[1]));
	}
}

#[test]
fn cold_order_eviction_reseed_and_no_fine_terrain_dependencies() -> anyhow::Result<()> {
	let query = bounds(-40960.0, -40960.0, 81920.0);
	let mut snapshots = Vec::new();
	for reverse in [false, true] {
		let storage = HcsgStorage::default();
		seed(&storage, 42);
		let mut cx = GenerationContext::new(&storage);
		let mut ids = cx.original_ids_for::<RegionalLandformCell>(query);
		if reverse {
			ids.reverse();
		}
		for OriginalId(id) in ids {
			cx.get_or_generate::<RegionalLandformCell>(id)
				.ok_or_else(|| anyhow::anyhow!("region missing"))?;
		}
		let first = RegionalTerrain::gather(&mut cx, query)
			.ok_or_else(|| anyhow::anyhow!("survey missing"))?;
		let points = [(-34000.0, -26000.0), (-1.0, 0.0), (10000.0, 20000.0), (28000.0, 29000.0)];
		let heights: Vec<_> = points.iter().map(|&(x, z)| first.height_at(x, z)).collect();
		storage.clear::<RegionalLandformCell>();
		let rebuilt = RegionalTerrain::gather(&mut cx, query)
			.ok_or_else(|| anyhow::anyhow!("rebuild missing"))?;
		assert_eq!(
			heights,
			points.iter().map(|&(x, z)| rebuilt.height_at(x, z)).collect::<Vec<_>>()
		);
		assert_eq!(storage.len::<PreWatershedTerrain>(), 0);
		assert_eq!(storage.len::<Terrain>(), 0);
		snapshots.push(heights);
	}
	assert_eq!(snapshots[0], snapshots[1]);
	let different = RegionalTerrain::from_config(
		&TerrainConfig::new(71),
		&TerrainStampConfigs::from_world_seed(71),
		query,
	);
	assert_ne!(snapshots[0][2], different.height_at(10000.0, 20000.0));
	Ok(())
}

#[test]
fn range_plain_plateau_and_rough_enclave_remain_distinct() {
	let config = TerrainConfig::new(57);
	let stamps = TerrainStampConfigs::from_world_seed(57);
	let survey = RegionalTerrain::from_config(&config, &stamps, bounds(0.0, 0.0, 40960.0));
	let plateau = stamps.character.plateau_center(Vec2::ZERO);
	let plain = stamps.character.plain_center(Vec2::ZERO) + Vec2::new(3000.0, 0.0);
	let enclave = stamps.character.enclave_center(Vec2::ZERO);
	// Seed 57 contains all three features in the same child.
	let range = &survey
		.regions
		.iter()
		.find(|r| r.cell.min.x == 0.0 && r.cell.min.z == 0.0)
		.expect("local region")
		.stamps
		.spine;
	assert!(!range.is_empty());
	assert!(range.iter().all(|p| survey.height_at(p.x, p.y) > 400.0));
	let span = |center: Vec2| {
		let heights: Vec<_> = (-10..=10)
			.map(|i| survey.height_at(center.x + i as f32 * 50.0, center.y))
			.collect();
		heights.iter().copied().fold(f32::NEG_INFINITY, f32::max)
			- heights.iter().copied().fold(f32::INFINITY, f32::min)
	};
	assert!(span(enclave) > span(plain) * 2.0);
	assert!(span(plateau) < 10.0);
	assert!(survey.height_at(plateau.x, plateau.y) > survey.height_at(plain.x, plain.y) + 300.0);
}

#[test]
fn regional_bluffs_have_extended_faces_and_gentle_breaks() {
	const STEP_M: f32 = 40.0;
	const STEEP_GRADE: f32 = 1.5;
	const GENTLE_GRADE: f32 = 0.7;
	// These cells contain both a plateau and a local ridge.
	for seed in [3, 13, 42, 57] {
		let field = TerrainCharacterField::new(seed);
		let cell = RegionalLandformLayout::from_character(field).grid.cell_bounds(0, 0);
		let region =
			RegionalLandformCell::from_config(cell, field, TerrainConfig::new(seed).height_scale);
		// Isolate authored relief from underlying noise. Walk from the top
		// down both flanks, repeating the traverse along each landform.
		let height = |p: Vec2| region.stamps.apply_elevation(0.0, p.x, p.y);
		let spine = &region.stamps.spine;
		let axis = (spine[5] - spine[3]).normalize();
		for (name, center, along, across) in [
			("plateau", field.plateau_center(Vec2::ZERO), Vec2::X * 200.0, Vec2::Y),
			("range", spine[4], axis * 400.0, axis.perp()),
		] {
			let mut longest_face = 0;
			let mut gentle = 0;
			for direction in [across, -across] {
				let mut run = 0;
				for i in -20..=20 {
					let start = center + along * i as f32;
					let mut last = height(start);
					let mut steepest = 0.0_f32;
					for j in 1..=200 {
						let next = height(start + direction * (STEP_M * j as f32));
						steepest = steepest.max((last - next).abs() / STEP_M);
						last = next;
					}
					run = if steepest > STEEP_GRADE { run + 1 } else { 0 };
					longest_face = longest_face.max(run);
					if steepest < GENTLE_GRADE {
						gentle += 1;
					}
				}
			}
			assert!(longest_face >= 6, "{name} seed {seed} lacks a kilometre of sustained bluff");
			assert!(gentle >= 12, "{name} seed {seed} is enclosed by steep faces");
		}
	}
}

#[test]
fn disabled_regional_field_recovers_legacy_noise_exactly() {
	let config = TerrainConfig::new(42);
	let mut stamps = TerrainStampConfigs::from_world_seed(42);
	stamps.character.enabled = false;
	let survey =
		RegionalTerrain::from_config(&config, &stamps, bounds(-40960.0, -40960.0, 81920.0));
	let legacy = BaseTerrainNoise::from_config(&config);
	for (x, z) in [(0.0, 0.0), (10000.0, 15000.0), (-18400.0, -27000.0)] {
		assert_eq!(survey.height_at(x, z), legacy.height_at(x, z));
	}
}

/// Reproducible CPU diagnostic; normal CI does not collect timing observations.
#[test]
#[ignore = "manual regional sampling/occupancy benchmark"]
fn regional_diagnostic() -> anyhow::Result<()> {
	use crate::terrain::*;
	use std::time::Instant;
	for world_seed in [42, 71, 127, 256] {
		let storage = HcsgStorage::default();
		seed(&storage, world_seed);
		let mut cx = GenerationContext::new(&storage);
		let field = TerrainStampConfigs::from_world_seed(world_seed).character;
		let regional = RegionalLandformCell::from_config(
			RegionalLandformLayout::from_character(field).grid.cell_bounds(0, 0),
			field,
			500.0,
		);
		let Some(&summit) = regional.stamps.spine.get(4) else { continue };
		let pass = regional.stamps.spine[3];
		let tangent = (regional.stamps.spine[5] - regional.stamps.spine[3]).normalize_or_zero();
		let shoulder = summit + Vec2::new(-tangent.y, tangent.x) * 1200.0;
		let locations = [
			("plain", field.plain_center(Vec2::ZERO) + Vec2::new(3000.0, 0.0)),
			("enclave", field.enclave_center(Vec2::ZERO)),
			("plateau", field.plateau_center(Vec2::ZERO)),
			("crest", Vec2::new(10240.0, 20480.0)),
			("summit", summit),
			("pass", pass),
			("shoulder", shoulder),
		];
		for (label, center) in locations {
			let domain = bounds(center.x - 1000.0, center.y - 1000.0, 2000.0);
			let start = Instant::now();
			let survey = RegionalTerrain::gather(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("survey missing"))?;
			let coarse_us = start.elapsed().as_micros();
			let start = Instant::now();
			let mut jersey = JerseyStamps::default();
			jersey
				.pull_in::<PlateauHighPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("plateau high missing"))?;
			jersey
				.pull_in::<MassifHighPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("massif high missing"))?;
			jersey
				.pull_in::<CanyonHighPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("canyon high missing"))?;
			jersey
				.pull_in::<PocketWaterHighPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("pocket high missing"))?;
			jersey
				.pull_in::<RollingHighPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("rolling high missing"))?;
			jersey
				.pull_in::<ValleyHighPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("valley high missing"))?;
			jersey
				.pull_in::<PlateauLowPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("plateau low missing"))?;
			jersey
				.pull_in::<MassifLowPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("massif low missing"))?;
			jersey
				.pull_in::<CanyonLowPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("canyon low missing"))?;
			jersey
				.pull_in::<PocketWaterLowPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("pocket low missing"))?;
			jersey
				.pull_in::<RollingLowPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("rolling low missing"))?;
			jersey
				.pull_in::<ValleyLowPassStampCell>(&mut cx, domain)
				.ok_or_else(|| anyhow::anyhow!("valley low missing"))?;
			let jersey_us = start.elapsed().as_micros();
			let mut operations: Vec<_> =
				survey.regions.iter().flat_map(|r| r.stamps.modulations.clone()).collect();
			operations.extend_from_slice(&jersey.modulations);
			let sdf = PreWatershedTerrain::compose_sdf(&survey.base, &operations);
			let start = Instant::now();
			let mut min = f32::INFINITY;
			let mut max = f32::NEG_INFINITY;
			let mut delta_sum = 0.0;
			let mut slope_sum = 0.0;
			let mut slopes = Vec::new();
			let mut regional_slopes = Vec::new();
			let mut base_slopes = Vec::new();
			let mut max_delta = 0.0_f32;
			let mut detail20 = Vec::new();
			let mut detail80 = Vec::new();
			for z in 0..32 {
				for x in 0..32 {
					let p = center + Vec2::new(x as f32 - 15.5, z as f32 - 15.5) * 50.0;
					let h = sdf.terrain().height_at_with_all_modulations(p.x, p.y);
					min = min.min(h);
					max = max.max(h);
					let delta = (h - survey.height_at(p.x, p.y)).abs();
					delta_sum += delta;
					max_delta = max_delta.max(delta);
					let dx = sdf.terrain().height_at_with_all_modulations(p.x + 5.0, p.y)
						- sdf.terrain().height_at_with_all_modulations(p.x - 5.0, p.y);
					let dz = sdf.terrain().height_at_with_all_modulations(p.x, p.y + 5.0)
						- sdf.terrain().height_at_with_all_modulations(p.x, p.y - 5.0);
					let slope = Vec2::new(dx, dz).length() / 10.0;
					slope_sum += slope;
					slopes.push(slope);
					let regional_dx =
						survey.height_at(p.x + 5.0, p.y) - survey.height_at(p.x - 5.0, p.y);
					let regional_dz =
						survey.height_at(p.x, p.y + 5.0) - survey.height_at(p.x, p.y - 5.0);
					regional_slopes.push(Vec2::new(regional_dx, regional_dz).length() / 10.0);
					let base_dx = survey.base.height_at(p.x + 5.0, p.y)
						- survey.base.height_at(p.x - 5.0, p.y);
					let base_dz = survey.base.height_at(p.x, p.y + 5.0)
						- survey.base.height_at(p.x, p.y - 5.0);
					base_slopes.push(Vec2::new(base_dx, base_dz).length() / 10.0);
					for (radius, values) in [(20.0, &mut detail20), (80.0, &mut detail80)] {
						let neighbors = [Vec2::X, Vec2::NEG_X, Vec2::Y, Vec2::NEG_Y]
							.iter()
							.map(|axis| {
								let q = p + *axis * radius;
								sdf.terrain().height_at_with_all_modulations(q.x, q.y)
							})
							.sum::<f32>() * 0.25;
						values.push((h - neighbors).abs());
					}
				}
			}
			slopes.sort_by(f32::total_cmp);
			regional_slopes.sort_by(f32::total_cmp);
			base_slopes.sort_by(f32::total_cmp);
			detail20.sort_by(f32::total_cmp);
			detail80.sort_by(f32::total_cmp);
			println!("region={label} seed={world_seed} center={center:?} domain=2000m occupied_leaves={} coarse_us={coarse_us} jersey_us={jersey_us} samples=1024 height_range_m={:.3} mean_abs_jersey_delta_m={:.3} mean_slope={:.5} p95_slope={:.5} p99_slope={:.5} max_slope={:.5} base_p95_slope={:.5} regional_p95_slope={:.5} max_abs_jersey_delta_m={max_delta:.3} detail20_p95_m={:.3} detail80_p95_m={:.3} center_height_m={:.3} mean_query_us={:.3}",
			jersey.leaves.len(), max-min, delta_sum/1024.0, slope_sum/1024.0, slopes[972], slopes[1013], slopes[1023], base_slopes[972], regional_slopes[972], detail20[972], detail80[972], sdf.terrain().height_at_with_all_modulations(center.x,center.y), start.elapsed().as_micros() as f64 / (1024.0 * 22.0));
		}
		assert_eq!(storage.len::<PreWatershedTerrain>(), 0);
		assert_eq!(storage.len::<Terrain>(), 0);
	}
	Ok(())
}

#[test]
fn legacy_jersey_keeps_original_operation_order_and_edge_fades() {
	use crate::terrain::stamps::shared::{family_seed, sample_strength};
	use crate::terrain::RollingLowPassStampCell;
	use terrain_stamps::{RollingGround, StampStrength};
	let config = TerrainConfig::new(42);
	let base = BaseTerrainNoise::from_config(&config);
	let mut stamps = TerrainStampConfigs::from_world_seed(42);
	stamps.character.enabled = false;
	stamps.rolling.low_pass.likelihood = 1.0;
	let cell = bounds(0.0, 0.0, 320.0);
	let seed = family_seed(42, cell, 66);
	let family = &stamps.rolling.low_pass;
	let params =
		family
			.stamp
			.with_strength(sample_strength(seed, family.strength_min, family.strength_max));
	let original = StampModulation::bind_all(
		RollingGround::from_bounds(bounds2(cell), seed, params).stamp.modulations,
		bounds2(cell),
	);
	let rebuilt = RollingLowPassStampCell::on_leaf(cell, &stamps, &base);
	for z in [0.0, 3.0, 10.0, 160.0, 319.0, 320.0] {
		for x in [0.0, 3.0, 10.0, 160.0, 319.0, 320.0] {
			let apply = |ops: &[StampModulation]| {
				ops.iter().fold(base.height_at(x, z), |h, op| op.modify_elevation(h, x, z))
			};
			assert_eq!(apply(&original), apply(&rebuilt.modulations));
		}
	}
}

#[test]
fn parent_ranges_cross_local_seams_and_children_have_different_feature_sets() {
	let mut inventories = std::collections::BTreeSet::new();
	let mut crossing = false;
	for seed in 0..24 {
		let stamps = TerrainStampConfigs::from_world_seed(seed);
		let field = stamps.character;

		let layout = RegionalLandformLayout::from_character(field);
		let child = RegionalLandformCell::from_config(layout.grid.cell_bounds(0, 0), field, 500.0);
		inventories.insert((field.lowlands(Vec2::ZERO), child.stamps.modulations.len()));
		let parent =
			RegionalLandformCell::from_config(layout.systems.cell_bounds(0, 0), field, 500.0);
		for edge in parent.stamps.spine.windows(2) {
			if edge[0].x.signum() == edge[1].x.signum() {
				continue;
			}
			let p = edge[0].lerp(edge[1], -edge[0].x / (edge[1].x - edge[0].x));
			let h = |x| parent.stamps.apply_elevation(0.0, x, p.y);
			assert!(h(0.0) > 100.0 && (h(-0.1) - h(0.1)).abs() < 1.0);
			let side = |x| {
				RegionalTerrain::from_config(
					&TerrainConfig::new(seed),
					&stamps,
					bounds(x, p.y - 80.0, 160.0),
				)
				.height_at(0.0, p.y)
			};
			assert_eq!(side(-160.0), side(0.0));
			crossing = true;
		}
	}
	assert!(crossing && inventories.len() >= 6);
	assert!(inventories.contains(&((false, false), 0)));
}
