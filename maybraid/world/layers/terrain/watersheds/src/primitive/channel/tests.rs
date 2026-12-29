use bevy_math::Vec2;
use procedural_common::Bounds2;

use crate::{nodes_from_polyline, HydroComplex, HydroNode, HydroParams};

fn network_reach(path: &[Vec2], levels: &[f32], reach: u64, from: u64, to: u64) -> Vec<HydroNode> {
	let mut nodes =
		nodes_from_polyline(path, levels, 60.0, 8.0, &HydroParams::default(), 0.0, None);
	HydroNode::apply_river_topology(&mut nodes, reach, from, to);
	for node in &mut nodes {
		node.body_key = Some(1);
		node.downstream = Some(Vec2::X);
	}
	nodes
}

#[test]
fn network_centerlines_keep_exact_falling_levels_through_a_join() -> anyhow::Result<()> {
	let mut nodes = network_reach(&[Vec2::ZERO, Vec2::new(200.0, 0.0)], &[10.0, 8.0], 1, 1, 2);
	nodes.extend(network_reach(
		&[Vec2::new(200.0, 0.0), Vec2::new(200.0, 200.0)],
		&[8.0, 0.0],
		2,
		2,
		3,
	));
	// Nearby, much higher water sharing the basin body is not this junction.
	nodes.extend(network_reach(
		&[Vec2::new(0.0, -15.0), Vec2::new(190.0, -15.0)],
		&[100.0, 90.0],
		3,
		4,
		5,
	));
	let hydro =
		HydroComplex::new(Bounds2::from_xz(-200.0, -200.0, 500.0, 500.0), 42).with_hydro(nodes);
	let mut previous = f32::INFINITY;
	for i in 0..=400 {
		let (p, expected) = if i <= 200 {
			(Vec2::new(i as f32, 0.0), 10.0 - i as f32 * 0.01)
		} else {
			(Vec2::new(200.0, (i - 200) as f32), 8.0 - (i - 200) as f32 * 0.04)
		};
		let height = hydro
			.surface_at(p.x, p.y)
			.ok_or_else(|| anyhow::anyhow!("missing network water"))?;
		assert!((height - expected).abs() < 0.00001, "{p:?}: {height} vs {expected}");
		assert!(height <= previous + 0.00001, "downstream rise at {p:?}");
		previous = height;
	}
	// Cross the nearest-segment bisector off-axis: the connected candidate set
	// and reciprocal-distance normalization remain continuous as ownership flips.
	let a = hydro.surface_at(180.0 - 0.001, 20.0).ok_or_else(|| anyhow::anyhow!("join"))?;
	let b = hydro.surface_at(180.0 + 0.001, 20.0).ok_or_else(|| anyhow::anyhow!("join"))?;
	assert!((a - b).abs() < 0.001);
	Ok(())
}

#[test]
fn network_short_segment_joins_and_reconstruction_are_continuous() -> anyhow::Result<()> {
	let path = [Vec2::ZERO, Vec2::new(40.0, 0.0), Vec2::new(40.0, 40.0), Vec2::new(80.0, 40.0)];
	let nodes = network_reach(&path, &[10.0, 9.0, 8.0, 7.0], 8, 1, 2);
	let mut reversed = nodes.clone();
	reversed.reverse();
	let bounds = Bounds2::from_xz(-100.0, -100.0, 200.0, 200.0);
	let a = HydroComplex::new(bounds, 42).with_hydro(nodes);
	let b = HydroComplex::new(bounds, 42).with_hydro(reversed);
	for i in 0..100 {
		let p = Vec2::new(10.0 + i as f32 * 0.5, 20.0);
		let low = a.surface_at(p.x - 0.001, p.y).ok_or_else(|| anyhow::anyhow!("low"))?;
		let high = a.surface_at(p.x + 0.001, p.y).ok_or_else(|| anyhow::anyhow!("high"))?;
		assert!((low - high).abs() < 0.001, "jump at {p:?}");
		assert_eq!(a.surface_at(p.x, p.y), b.surface_at(p.x, p.y));
	}
	Ok(())
}

#[test]
fn network_falling_current_never_uses_an_uphill_fallback_but_flat_flow_survives() {
	let path = [Vec2::ZERO, Vec2::new(200.0, 0.0)];
	let bounds = Bounds2::from_xz(-100.0, -100.0, 300.0, 100.0);
	let falling =
		HydroComplex::new(bounds, 42).with_hydro(network_reach(&path, &[10.0, 8.0], 1, 1, 2));
	let flat = HydroComplex::new(bounds, 42).with_hydro(network_reach(&path, &[8.0, 8.0], 2, 3, 4));
	let p = Vec2::new(100.0, 0.0);
	assert_eq!(
		falling.surface_flow(p, bevy_math::Vec3::new(-0.1, 1.0, 0.0), 8.0).velocity,
		Vec2::ZERO
	);
	assert!(falling.surface_flow(p, bevy_math::Vec3::new(0.1, 1.0, 0.0), 8.0).velocity.x > 0.0);
	assert!(flat.surface_flow(p, bevy_math::Vec3::Y, 8.0).velocity.x > 0.0);
}

#[test]
fn network_flat_lake_mouth_and_legacy_unlabelled_blending_survive() -> anyhow::Result<()> {
	use crate::{Ellipse, HydroElevation, HydroFootprint, HydroPrimitive, RadialBowl};
	let path = [Vec2::ZERO, Vec2::new(100.0, 0.0), Vec2::new(200.0, 0.0)];
	let mut nodes = network_reach(&path, &[10.0, 8.0, 8.0], 1, 1, 2);
	nodes.push(
		HydroNode::new(
			HydroPrimitive {
				footprint: HydroFootprint::Ellipse(Ellipse {
					center: Vec2::new(200.0, 0.0),
					radii: Vec2::splat(95.0),
					rotation: 0.0,
				}),
				elevation: HydroElevation::Radial(RadialBowl { surface: 8.0, center_depth: 20.0 }),
				influence_pad: 0.0,
			},
			HydroParams::default(),
			0.0,
		)
		.with_body_key(1),
	);
	let hydro =
		HydroComplex::new(Bounds2::from_xz(-100.0, -200.0, 400.0, 200.0), 42).with_hydro(nodes);
	for x in [110.0, 150.0, 200.0, 250.0, 290.0] {
		assert_eq!(hydro.surface_at(x, 0.0), Some(8.0));
	}
	let mut legacy = network_reach(&[Vec2::ZERO, Vec2::new(200.0, 0.0)], &[10.0, 8.0], 4, 4, 5);
	legacy.extend(network_reach(
		&[Vec2::new(0.0, 10.0), Vec2::new(200.0, 10.0)],
		&[20.0, 18.0],
		5,
		6,
		7,
	));
	for node in &mut legacy {
		node.river_topology = None;
	}
	let legacy = HydroComplex::new(hydro.bounds, 42).with_hydro(legacy);
	let p = Vec2::new(100.0, 5.0);
	assert_eq!(legacy.surface_contributors(p).len(), 2);
	assert!(
		(legacy.surface_at(p.x, p.y).ok_or_else(|| anyhow::anyhow!("legacy surface"))? - 14.0)
			.abs() < 0.0001
	);
	Ok(())
}

#[test]
fn wet_width_varies_smoothly_with_shared_stations_and_nominal_endpoints() {
	let path = [Vec2::ZERO, Vec2::new(2000.0, 0.0), Vec2::new(8000.0, 0.0)];
	let nodes = river(&path, Vec2::ZERO);
	assert_eq!(nodes[0].reach_half_width(path[0]), 80.0);
	assert_eq!(nodes[1].reach_half_width(path[2]), 80.0);
	assert_eq!(nodes[0].reach_half_width(path[1]), nodes[1].reach_half_width(path[1]));
	let widths: Vec<_> = (5..75)
		.map(|i| {
			let p = Vec2::new(i as f32 * 100.0, 0.0);
			let n = if p.x <= 2000.0 { &nodes[0] } else { &nodes[1] };
			let width = n.reach_half_width(p);
			assert!((62.4..=80.0).contains(&width));
			assert!((n.reach_half_width(p + Vec2::X * 0.01) - width).abs() < 0.01);
			let bank = Vec2::new(p.x, width);
			assert!(n.phi(bank).abs() < 0.001);
			assert!(n.phi(bank + Vec2::Y) > 0.0);
			assert!(n.phi(bank - Vec2::Y) < 0.0);
			assert!((n.bed_level(bank) - n.surface_level(bank)).abs() < 0.001);
			width
		})
		.collect();
	let minimum = widths.iter().copied().fold(f32::INFINITY, f32::min);
	let maximum = widths.iter().copied().fold(0.0_f32, f32::max);
	assert!(maximum - minimum > 2.0, "width must vary downstream: {minimum}..{maximum}");
	let hydro = HydroComplex::new(Bounds2::from_xz(-500.0, -500.0, 8500.0, 500.0), 42)
		.with_hydro(nodes.clone());
	let p = Vec2::new(4000.0, nodes[1].reach_half_width(Vec2::new(4000.0, 0.0)) + 1.0);
	assert!(hydro.surface_at(p.x, p.y).is_none(), "old nominal-bank strip must be dry");
	assert_eq!(hydro.surface_flow(p, bevy_math::Vec3::Y, 8.0).velocity, Vec2::ZERO);
	let center = Vec2::new(4000.0, 0.0);
	let inner = Vec2::new(4000.0, nodes[1].reach_half_width(center) * 0.5);
	assert!(
		hydro
			.surface_flow(inner, bevy_math::Vec3::new(-0.001, 1.0, 0.0), 8.0)
			.velocity
			.length() > 0.0
	);
	assert!(
		nodes[1].surface_level(center) - hydro.modify_elevation(110.5, center.x, center.y) >= 2.99
	);
	assert!(nodes.iter().all(|n| n.inbounds(hydro.bounds)));
}

fn river(path: &[Vec2], junction: Vec2) -> Vec<HydroNode> {
	let levels: Vec<_> = (0..path.len()).map(|i| 100.0 - i as f32).collect();
	let mut params = HydroParams::default();
	params.rim.width = 28.0;
	params.rim.minimum_containment = true;
	params.apron.width = 180.0;
	params.shore_blend = 12.0;
	params.rim_apron_blend = 12.0;
	let shore = crate::HydroBackfill::ExposedRim(crate::RimBackfill {
		noise: terrain_stamps::RegionNoise::from_seed(42, 0.025, 3.0),
		band: 32.0,
		add_only: true,
	});
	let mut nodes: Vec<_> =
		nodes_from_polyline(path, &levels, 80.0, 8.0, &params, 0.0, Some(&shore))
			.into_iter()
			.map(|n| n.with_body_key(1).with_reserved_clearance(3.0))
			.collect();
	HydroNode::apply_river_sections(&mut nodes, path, 2.0e8, junction, 42);
	nodes
}

#[test]
fn actual_bend_cross_sections_have_inner_shelf_and_outer_cut_bank() {
	let path =
		[Vec2::ZERO, Vec2::new(400.0, 0.0), Vec2::new(700.0, 300.0), Vec2::new(700.0, 700.0)];
	let nodes = river(&path, Vec2::ZERO);
	let hydro = HydroComplex::new(Bounds2::from_xz(-500.0, -500.0, 1500.0, 1500.0), 42)
		.with_hydro(nodes.clone());
	let center = (path[1] + path[2]) * 0.5;
	let axis = (path[2] - path[1]).normalize();
	let left = Vec2::new(-axis.y, axis.x);
	let half_sample = nodes[1].reach_half_width(center) * 0.5;
	let inner = center + left * half_sample;
	let outer = center - left * half_sample;
	let inner_bed = hydro.modify_elevation(140.0, inner.x, inner.y);
	let outer_bed = hydro.modify_elevation(140.0, outer.x, outer.y);
	assert!(inner_bed > outer_bed + 1.0, "inner={inner_bed}, outer={outer_bed}");
	for cross in [-40.0, 0.0, 40.0] {
		let p = center + left * cross;
		assert!(nodes[1].surface_level(p) - hydro.modify_elevation(140.0, p.x, p.y) >= 2.99);
	}
	// Reflecting the path reverses the deposited bank, not the physical result.
	let reflected: Vec<_> = path.iter().map(|p| Vec2::new(p.x, -p.y)).collect();
	let mirror = HydroComplex::new(hydro.bounds, 42).with_hydro(river(&reflected, Vec2::ZERO));
	assert!((mirror.modify_elevation(140.0, inner.x, -inner.y) - inner_bed).abs() < 0.001);
	assert!((mirror.modify_elevation(140.0, outer.x, -outer.y) - outer_bed).abs() < 0.001);
}

#[test]
fn morphology_preserves_surface_support_and_exact_graph_endpoints() {
	let path = [Vec2::ZERO, Vec2::new(1000.0, 0.0), Vec2::new(2000.0, 500.0)];
	let legacy = nodes_from_polyline(
		&path,
		&[100.0, 99.0, 98.0],
		80.0,
		8.0,
		&HydroParams::default(),
		0.0,
		None,
	);
	let mut shaped = legacy.clone();
	HydroNode::apply_river_sections(&mut shaped, &path, 2.0e8, Vec2::ONE, 42);
	for (i, original) in legacy.iter().enumerate() {
		assert!(original.river_section.is_none());
		let shaped = &shaped[i];
		assert_eq!(original.correction_index_bounds(), shaped.correction_index_bounds());
		for t in [0.0, 0.25, 0.5, 0.75, 1.0] {
			let p = path[i].lerp(path[i + 1], t);
			assert_eq!(original.surface_level(p), shaped.surface_level(p));
		}
		let endpoint = if i == 0 { path[0] } else { path[2] };
		assert_eq!(original.bed_level(endpoint), shaped.bed_level(endpoint));
	}
}

#[test]
fn confluence_scours_and_widens_deep_core_within_existing_banks() {
	let path = [Vec2::ZERO, Vec2::new(4000.0, 0.0)];
	let ordinary = river(&path, Vec2::ZERO);
	let joining = river(&path, Vec2::new(1.0, 0.0));
	for fraction in [0.0, 0.5, 0.8] {
		let p = Vec2::new(200.0, ordinary[0].reach_half_width(Vec2::new(200.0, 0.0)) * fraction);
		assert!(joining[0].bed_level(p) < ordinary[0].bed_level(p) - 0.5);
	}
	for cross in [-80.0, 80.0] {
		let p = Vec2::new(200.0, cross);
		assert_eq!(joining[0].bed_level(p), joining[0].surface_level(p));
	}
	let depths: Vec<_> = (1..30)
		.map(|i| {
			let p = Vec2::new(i as f32 * 100.0, 0.0);
			ordinary[0].surface_level(p) - ordinary[0].bed_level(p)
		})
		.collect();
	let min = depths.iter().copied().fold(f32::INFINITY, f32::min);
	let max = depths.iter().copied().fold(f32::NEG_INFINITY, f32::max);
	assert!(max - min > 0.2, "pool/riffle sequence must change bed depth");
}

#[test]
fn composed_dry_banks_are_asymmetric_contained_and_continuous() {
	let path =
		[Vec2::ZERO, Vec2::new(400.0, 0.0), Vec2::new(700.0, 300.0), Vec2::new(700.0, 700.0)];
	let nodes = river(&path, Vec2::ZERO);
	let hydro = HydroComplex::new(Bounds2::from_xz(-500.0, -500.0, 1500.0, 1500.0), 42)
		.with_hydro(nodes.clone());
	let mut legacy_nodes = nodes.clone();
	for node in &mut legacy_nodes {
		node.river_section = None;
	}
	let legacy = HydroComplex::new(hydro.bounds, 42).with_hydro(legacy_nodes);
	let center = (path[1] + path[2]) * 0.5;
	let axis = (path[2] - path[1]).normalize();
	let left = Vec2::new(-axis.y, axis.x);
	let sample = |cross: f32| {
		let p = center + left * cross;
		hydro.modify_elevation(110.5, p.x, p.y)
	};
	let inner = sample(108.0);
	let outer = sample(-108.0);
	let cliff = center + left * 108.0;
	let cliff_before = legacy.modify_elevation(800.0, cliff.x, cliff.y);
	let cliff_after = hydro.modify_elevation(800.0, cliff.x, cliff.y);
	assert!(cliff_after >= cliff_before - 20.0, "inner shelves must preserve high cliffs");
	assert!(outer - inner > 5.0, "dry bank asymmetry missing: inner={inner}, outer={outer}");
	assert!(
		inner > 99.0 && inner < 108.5,
		"inner shelf must remain dry and lower its incoming bank: {inner}"
	);
	assert!(outer > 111.0, "outer bank must retain a steeper face: {outer}");
	for side in [-1.0, 1.0] {
		for distance in [80.0, 102.0, 108.0, 114.0, 288.0] {
			assert!(
				(sample(side * (distance - 0.01)) - sample(side * (distance + 0.01))).abs() < 0.1,
				"bank seam at cross={}",
				side * distance
			);
		}
	}
	// Mouth/endcap bank profiles retain the exact pre-opt-in recipe.
	let p = path[0] + Vec2::new(0.0, 108.0);
	assert_eq!(hydro.modify_elevation(110.5, p.x, p.y), legacy.modify_elevation(110.5, p.x, p.y));
	let p = Vec2::new(-400.0, -400.0);
	assert_eq!(hydro.modify_elevation(110.5, p.x, p.y), 110.5);
}

#[test]
fn precomputed_sections_handle_duplicate_path_vertices_without_losing_alignment() {
	let path =
		[Vec2::ZERO, Vec2::new(1000.0, 0.0), Vec2::new(1000.0, 0.0), Vec2::new(2000.0, 100.0)];
	let nodes = river(&path, Vec2::ZERO);
	assert_eq!(nodes.len(), 2);
	assert!(nodes.iter().all(|node| node.river_section.is_some()));
	assert!(nodes.iter().all(|node| node.bed_level(node.sample_point()).is_finite()));
}

#[test]
fn gravel_favors_inside_bends_and_fades_at_confluences() -> anyhow::Result<()> {
	let path = [Vec2::ZERO, Vec2::new(400.0, 0.0), Vec2::new(400.0, 400.0)];
	let nodes = river(&path, Vec2::ZERO);
	let first = &nodes[0];
	let section = first.river_section.as_ref().ok_or_else(|| anyhow::anyhow!("no section"))?;
	let crate::HydroFootprint::Reach(segment) = &first.primitive.footprint else {
		anyhow::bail!("no channel");
	};
	let factor = |x, y| section.gravel_factor(segment, Vec2::new(x, y));
	assert!(factor(300.0, 80.0) > 1.25);
	assert!(factor(300.0, -80.0) < 0.75);
	assert_eq!(factor(300.0, 0.0), 1.0);
	assert_eq!(factor(0.0, 80.0), 1.0);
	Ok(())
}

#[test]
fn deposited_banks_cross_the_waterline_without_filling_the_flow_core() {
	let path = [Vec2::ZERO, Vec2::X * 5000.0];
	let original = river(&path, Vec2::ZERO).remove(0);
	let filled = original.clone().with_sediment(1.0);
	let height = |n: &HydroNode, p| HydroNode::elevation_blend(&[n], 110.0, p);
	let mut asymmetric = false;
	for i in 0..=50 {
		let p = Vec2::X * (i as f32 * 100.0);
		let width = filled.reach_half_width(p);
		let surface = filled.surface_level(p);
		let mut saw_beach = false;
		let mut saw_rock = false;
		for side in [Vec2::Y, Vec2::NEG_Y] {
			for fraction in [0.0, 0.125, 0.25] {
				let core = p + side * (width * fraction);
				assert!(height(&filled, core) <= surface - 2.99);
			}
			let bank = p + side * (width + 1.0);
			assert!(height(&filled, bank) >= filled.params.bank_target(surface, bank));
			let dry = p + side * (width - 8.0);
			let shallow = p + side * (width - 18.0);
			let depth = surface - height(&filled, shallow);
			// The inner sample is beyond the 12 m shore blend. The outer
			// sample is inside it and need only stay wet on the bare side.
			saw_beach |= height(&filled, dry) > surface
				&& height(&original, dry) < surface
				&& (0.0..1.5).contains(&depth);
			saw_rock |= depth >= 2.99
				&& height(&filled, dry) < surface
				&& height(&filled, dry) == height(&original, dry);
			if i == 0 || i == 50 {
				assert_eq!(height(&filled, shallow), height(&original, shallow));
			}
		}
		asymmetric |= saw_beach && saw_rock;
	}
	assert!(asymmetric, "expected a beach opposite an unchanged bank");
}

#[test]
fn wide_gravel_bars_can_leave_a_wet_side_channel() {
	let path = [Vec2::ZERO, Vec2::X * 24000.0];
	let mut nodes =
		nodes_from_polyline(&path, &[100.0, 98.0], 160.0, 10.0, &HydroParams::default(), 0.0, None);
	HydroNode::apply_river_sections(&mut nodes, &path, 4.0e9, Vec2::ZERO, 42);
	let original = nodes.remove(0).with_reserved_clearance(3.0);
	let filled = original.clone().with_sediment(1.0);
	let height = |n: &HydroNode, p| HydroNode::elevation_blend(&[n], 110.0, p);
	let mut split = false;
	for i in 1..240 {
		let p = Vec2::X * (i as f32 * 100.0);
		let width = filled.reach_half_width(p);
		let surface = filled.surface_level(p);
		for side in [Vec2::Y, Vec2::NEG_Y] {
			let point = |fraction| p + side * (width * fraction);
			let core = point(0.25);
			assert!(height(&filled, core) <= surface - 2.99);
			let gravel = point(0.74);
			let chute = point(0.84);
			split |= height(&filled, gravel) > surface
				&& height(&original, gravel) < surface
				&& height(&filled, chute) < surface - 0.5;
		}
	}
	assert!(split, "expected exposed sediment between two wet channels");
}

#[test]
fn irregular_fill_emerges_without_bars_and_preserves_a_clear_thread() -> anyhow::Result<()> {
	let path = [Vec2::ZERO, Vec2::X * 5000.0];
	let original = river(&path, Vec2::ZERO).remove(0);
	let filled = original.clone().with_bank_fill(1.0);
	let height = |n: &HydroNode, p| HydroNode::elevation_blend(&[n], 110.0, p);
	let super::HydroFootprint::Reach(segment) = &filled.primitive.footprint else {
		anyhow::bail!("expected a reach");
	};
	let section = filled
		.river_section
		.as_ref()
		.ok_or_else(|| anyhow::anyhow!("missing section"))?;
	let mut exposed = 0;
	let mut submerged = 0;
	for i in 0..=100 {
		let p = Vec2::X * (i as f32 * 50.0);
		let width = filled.reach_half_width(p);
		let level = filled.surface_level(p);
		let passage = section.passage(segment, i as f32 / 100.0);
		assert!(height(&filled, p) <= level - 2.99);
		for side in [Vec2::Y, Vec2::NEG_Y] {
			let edge = p + Vec2::Y * passage.offset + side * passage.radius;
			assert!(height(&filled, edge) <= level - 2.99);
			let q = p + side * (0.75 * width);
			let before = height(&original, q);
			let after = height(&filled, q);
			assert!(after >= before - 1e-4);
			if i == 0 || i == 100 {
				assert_eq!(before, after);
			}
			if before < level && after >= level {
				exposed += 1;
			}
			if before < after && after < level {
				submerged += 1;
			}
		}
	}
	assert!(exposed > 0 && submerged > 0, "dry={exposed}, shallow={submerged}");
	Ok(())
}

#[test]
fn sediment_can_cross_the_old_core_and_leave_water_behind_it() {
	let node = river(&[Vec2::ZERO, Vec2::X * 5000.0], Vec2::ZERO).remove(0).with_bank_fill(1.0);
	let mut incursions = 0;
	let mut detached = 0;
	for i in 1..250 {
		let center = Vec2::X * (i as f32 * 20.0);
		let width = node.reach_half_width(center);
		let level = node.surface_level(center);
		for side in [Vec2::Y, Vec2::NEG_Y] {
			let mut exposed = false;
			for distance in 1..width as i32 {
				let p = center + side * distance as f32;
				let dry = HydroNode::elevation_blend(&[&node], 110.0, p) >= level;
				if dry && !exposed && (distance as f32) < 0.30 * width {
					incursions += 1;
				}
				if exposed && !dry {
					detached += 1;
					break;
				}
				exposed |= dry;
			}
		}
	}
	assert!(incursions > 0, "the inner 30% remained completely off limits");
	assert!(detached > 0, "all deposits were attached to the bank");
}

#[test]
fn passage_varies_along_the_reach_independently_of_collinear_splits() -> anyhow::Result<()> {
	let end = Vec2::X * 5000.0;
	let whole = river(&[Vec2::ZERO, end], Vec2::ZERO);
	let split = river(&[Vec2::ZERO, end * 0.5, end], Vec2::ZERO);
	let at = |node: &HydroNode, t| -> anyhow::Result<super::Passage> {
		let super::HydroFootprint::Reach(segment) = &node.primitive.footprint else {
			anyhow::bail!("expected a reach");
		};
		let section =
			node.river_section.as_ref().ok_or_else(|| anyhow::anyhow!("missing section"))?;
		Ok(section.passage(segment, t))
	};
	let mut left = false;
	let mut right = false;
	let mut varying = false;
	let initial_radius = at(&whole[0], 0.0)?.radius;
	for i in 0..=100 {
		let t = i as f32 / 100.0;
		let a = at(&whole[0], t)?;
		let b = if i <= 50 { at(&split[0], 2.0 * t)? } else { at(&split[1], 2.0 * t - 1.0)? };
		assert!((a.radius - b.radius).abs() < 0.001);
		assert!((a.offset - b.offset).abs() < 0.001);
		assert!(a.offset.abs() + 3.0 <= a.radius);
		left |= a.offset > 1.0;
		right |= a.offset < -1.0;
		varying |= (a.radius - initial_radius).abs() > 3.0;
	}
	assert!(left && right && varying);
	Ok(())
}

#[test]
fn opposite_banks_vary_independently_across_collinear_splits() -> anyhow::Result<()> {
	let end = Vec2::X * 16000.0;
	let whole = river(&[Vec2::ZERO, end], Vec2::ZERO);
	let split = river(&[Vec2::ZERO, end * 0.5, end], Vec2::ZERO);
	let detail = |node: &HydroNode, p| -> anyhow::Result<f32> {
		let super::HydroFootprint::Reach(segment) = &node.primitive.footprint else {
			anyhow::bail!("expected a reach");
		};
		let section =
			node.river_section.as_ref().ok_or_else(|| anyhow::anyhow!("missing section"))?;
		Ok(section.bank_detail(segment, p))
	};
	let mut rough_left = false;
	let mut rough_right = false;
	for i in 0..=800 {
		let center = Vec2::X * (20.0 * i as f32);
		let offset = Vec2::Y * 60.0;
		let left = detail(&whole[0], center + offset)?;
		let right = detail(&whole[0], center - offset)?;
		rough_left |= left > 1.3 && right < 0.7;
		rough_right |= right > 1.3 && left < 0.7;
		assert_eq!(detail(&whole[0], center)?, 1.0);
		for (p, gain) in [(center + offset, left), (center - offset, right)] {
			let piece = &split[usize::from(i > 400)];
			assert!((detail(piece, p)? - gain).abs() < 0.0001);
			assert!((detail(&whole[0], p + Vec2::X * 0.1)? - gain).abs() < 0.002);
			if i == 0 || i == 800 {
				assert_eq!(gain, 1.0);
			}
		}
	}
	assert!(rough_left && rough_right);
	Ok(())
}

#[test]
fn overlapping_fills_and_bars_leave_a_clear_path_around_a_corner() -> anyhow::Result<()> {
	let corner = Vec2::X * 500.0;
	let path = [Vec2::ZERO, corner, corner + Vec2::Y * 500.0];
	let nodes: Vec<_> = river(&path, Vec2::ZERO)
		.into_iter()
		.map(|node| node.with_bank_fill(1.0).with_sediment(1.0))
		.collect();
	let refs = [&nodes[0], &nodes[1]];
	for i in 0..=100 {
		let distance = i as f32;
		for center in [corner - Vec2::X * distance, corner + Vec2::Y * distance] {
			// The passage includes a disc at the shared endpoint, even on
			// the outside of the bend beyond both segment projections.
			for offset in [Vec2::ZERO, Vec2::X, Vec2::NEG_Y, Vec2::new(0.7, -0.7)] {
				let p = center + offset * 3.0;
				let surface = HydroNode::blend_surface_elevation(&refs, p)
					.ok_or_else(|| anyhow::anyhow!("missing surface at {p:?}"))?;
				assert!(HydroNode::elevation_blend(&refs, 110.0, p) <= surface - 2.99);
			}
		}
	}
	Ok(())
}

#[test]
fn creek_entry_grades_into_the_protected_core_without_sediment() {
	let path = [Vec2::ZERO, Vec2::X * 1000.0];
	let mut params = HydroParams::default();
	params.shore_blend = 0.45 * 6.0;
	params.rim.minimum_containment = true;
	let mut nodes = nodes_from_polyline(&path, &[30.0; 2], 6.0, 3.5, &params, 0.0, None);
	HydroNode::apply_river_sections(&mut nodes, &path, 2.0e6, Vec2::ZERO, 17);
	let creek = nodes.remove(0).with_reserved_clearance(3.0);
	let center = Vec2::X * 500.0;
	let width = creek.reach_half_width(center);
	let depth = |fraction: f32| {
		let p = center + Vec2::Y * (width * fraction);
		30.0 - HydroNode::elevation_blend(&[&creek], 31.5, p)
	};
	assert!(depth(0.0) >= 2.99 && depth(0.25) >= 2.99);
	assert!((0.5..2.0).contains(&depth(0.6)));
	assert!(depth(1.0) < 0.0);
}

#[test]
fn trunk_retains_a_larger_share_of_dilute_sediment_than_a_creek() -> anyhow::Result<()> {
	let path = [Vec2::ZERO, Vec2::X * 5000.0];
	let reach = river(&path, Vec2::ZERO).remove(0).with_bank_fill(0.2);
	let section = reach
		.river_section
		.as_ref()
		.ok_or_else(|| anyhow::anyhow!("missing river section"))?;
	let weight = |radius| {
		let segment = super::ReachSegment { a: path[0], b: path[1], half_width: radius };
		section.fill_weight(&segment, Vec2::X * 2500., radius * 0.1)
	};
	assert!(weight(100.) > 0.99);
	assert!(weight(100.) > weight(50.));
	assert!(weight(50.) > weight(6.));
	Ok(())
}

#[test]
fn local_banks_move_independently_without_raising_the_inner_channel() -> anyhow::Result<()> {
	let end = Vec2::X * 4800.0;
	let base = river(&[Vec2::ZERO, end], Vec2::ZERO).remove(0);
	let node = base.clone().with_bank_inset(0.24).with_bank_fill(0.4);
	let split = river(&[Vec2::ZERO, end * 0.5, end], Vec2::ZERO);
	let mut asymmetry = 0.0_f32;
	for i in 0..=120 {
		let center = Vec2::X * (40.0 * i as f32);
		let edge = |side| center + Vec2::Y * (side * 80.0);
		let width = |side| node.reach_half_width(edge(side));
		let original = base.reach_half_width(center);
		asymmetry = asymmetry.max((width(1.0) - width(-1.0)).abs());
		for side in [-1.0, 1.0] {
			let w = width(side);
			assert!((original * 0.76..=original).contains(&w));
			let p = center + Vec2::Y * (side * w);
			assert!(node.phi(p).abs() < 0.001);
			assert!((node.bed_level(p) - node.surface_level(p)).abs() < 0.001);
			let child = split[usize::from(i >= 60)].clone().with_bank_inset(0.24);
			assert!((child.reach_half_width(p) - w).abs() < 0.001);
			if i == 0 || i == 120 {
				assert_eq!(w, original);
			}
		}
	}
	assert!(asymmetry > 6.0);
	let center = end * 0.5;
	let inset = node.reach_half_width(center);
	let super::HydroFootprint::Reach(segment) = &node.primitive.footprint else {
		anyhow::bail!("expected a reach")
	};
	let section = node.river_section.as_ref().ok_or_else(|| anyhow::anyhow!("missing section"))?;
	let shelf = section.fill_weight(segment, center + Vec2::Y * inset * 0.8, inset * 0.1);
	assert!(shelf > 0.9 && section.fill_weight(segment, center, inset) < shelf * 0.6);
	Ok(())
}
