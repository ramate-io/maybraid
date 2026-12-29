//! Local hydraulic regressions for #1692; no terrain generation is required.
use bevy_math::Vec2;
use procedural_common::Bounds2;
use terrain_stamps::RegionNoise;
use terrain_watersheds::{
	Bog, Ellipse, HydroBackfill, HydroComplex, HydroElevation, HydroFootprint, HydroNode,
	HydroParams, HydroPrimitive, Lake, NodeBackfill, RadialBowl, ReachProfile, ReachSegment,
	ResidualBackfill, RimBackfill, Stream, StreamsGraph,
};

fn lake(center: Vec2, radius: f32, surface: f32) -> HydroNode {
	let mut params = HydroParams::default();
	params.rim.width = 8.0;
	params.apron.width = 12.0;
	params.rim.lift = 1.0;
	params.shore_blend = 3.0;
	HydroNode::new(
		HydroPrimitive {
			footprint: HydroFootprint::Ellipse(Ellipse {
				center,
				radii: Vec2::splat(radius),
				rotation: 0.0,
			}),
			elevation: HydroElevation::Radial(RadialBowl { surface, center_depth: 8.0 }),
			influence_pad: 0.0,
		},
		params,
		0.0,
	)
	.with_body_key(7)
}

fn reach(a: Vec2, b: Vec2, levels: [f32; 2], width: f32) -> HydroNode {
	HydroNode::new(
		HydroPrimitive {
			footprint: HydroFootprint::Reach(ReachSegment { a, b, half_width: width }),
			elevation: HydroElevation::Reach(ReachProfile {
				surface_a: levels[0],
				surface_b: levels[1],
				center_depth: 5.0,
			}),
			influence_pad: 0.0,
		},
		HydroParams::default(),
		0.0,
	)
	.with_body_key(7)
	.with_downstream(b - a, 1_000.0)
	.with_reserved_clearance(2.0)
}

fn complex(nodes: Vec<HydroNode>) -> HydroComplex {
	HydroComplex::new(Bounds2::from_xz(-200.0, -200.0, 200.0, 200.0), 91).with_hydro(nodes)
}

#[test]
fn equal_and_near_equal_surfaces_never_depress() -> anyhow::Result<()> {
	let a = lake(Vec2::ZERO, 30.0, 30.0);
	let b = lake(Vec2::new(8.0, 0.0), 30.0, 30.0);
	let equal = complex(vec![a.clone(), b.clone()]);
	assert_eq!(equal.surface_at(4.0, 0.0), Some(30.0));
	let mut near = b.clone();
	near.primitive.elevation =
		HydroElevation::Radial(RadialBowl { surface: 30.0001, center_depth: 8.0 });
	let c = complex(vec![a.clone(), near.clone()]);
	let reversed = complex(vec![near, a]);
	for i in -28..36 {
		let x = i as f32;
		let w = c.surface_at(x, 0.0).ok_or_else(|| anyhow::anyhow!("missing surface at {x}"))?;
		assert!((30.0..=30.0001).contains(&w));
		assert_eq!(Some(w), reversed.surface_at(x, 0.0));
	}
	let independent = complex(vec![b.with_body_key(10), lake(Vec2::ZERO, 30.0, 80.0)]);
	assert_eq!(independent.surface_at(0.0, 0.0), Some(30.0));
	Ok(())
}

#[test]
fn entering_contributor_has_no_level_step() -> anyhow::Result<()> {
	let c = complex(vec![lake(Vec2::ZERO, 40.0, 30.0), lake(Vec2::new(20.0, 0.0), 20.0, 31.0)]);
	let before = c.surface_at(-0.001, 0.0).ok_or_else(|| anyhow::anyhow!("before"))?;
	let after = c.surface_at(0.001, 0.0).ok_or_else(|| anyhow::anyhow!("after"))?;
	assert!((after - before).abs() < 1e-4);
	Ok(())
}

#[test]
fn confluence_inlet_and_outlet_stay_downhill() -> anyhow::Result<()> {
	let junction = Vec2::ZERO;
	let c = complex(vec![
		reach(Vec2::new(-80.0, 40.0), junction, [36.0, 30.0], 10.0),
		reach(Vec2::new(-80.0, -40.0), junction, [36.0, 30.0], 10.0),
		reach(junction, Vec2::new(50.0, 0.0), [30.0, 28.0], 12.0),
		lake(Vec2::new(75.0, 0.0), 35.0, 28.0),
		reach(Vec2::new(90.0, 0.0), Vec2::new(160.0, 0.0), [28.0, 25.0], 10.0),
	]);
	for path in [
		[Vec2::new(-70.0, 35.0), junction],
		[Vec2::new(-70.0, -35.0), junction],
		[junction, Vec2::new(155.0, 0.0)],
	] {
		let mut previous = f32::INFINITY;
		for i in 0..=500 {
			let p = path[0].lerp(path[1], i as f32 / 500.0);
			let w = c.surface_at(p.x, p.y).ok_or_else(|| anyhow::anyhow!("dry route {p:?}"))?;
			assert!(w <= previous + 1e-4, "uphill at {p:?}: {previous} -> {w}");
			previous = w;
		}
	}
	Ok(())
}

#[test]
fn exposed_union_suppresses_buried_rim_but_keeps_outer_shore() -> anyhow::Result<()> {
	let recipe =
		RimBackfill { noise: RegionNoise::from_seed(94, 0.05, 12.0), band: 8.0, add_only: true };
	let a = lake(Vec2::ZERO, 30.0, 30.0).with_backfill(HydroBackfill::ExposedRim(recipe.clone()));
	let b = lake(Vec2::new(20.0, 0.0), 30.0, 30.0);
	let nodes = [&a, &b];
	let p = Vec2::new(28.0, 0.0);
	let bare = HydroNode::elevation_blend_without_backfill(&nodes, 40.0, p);
	assert_eq!(HydroNode::elevation_blend(&nodes, 40.0, p), bare);
	let outer = Vec2::new(-29.0, 0.0);
	let bare = HydroNode::elevation_blend_without_backfill(&nodes, 40.0, outer);
	assert!(HydroNode::elevation_blend(&nodes, 40.0, outer) > bare + 0.01);
	// A point inside one bowl can still be within the true exterior shore band.
	let inside = Vec2::new(0.0, 28.0);
	let bare = HydroNode::elevation_blend_without_backfill(&nodes, 40.0, inside);
	assert!(HydroNode::elevation_blend(&nodes, 40.0, inside) > bare);
	Ok(())
}

#[test]
fn cliff_containment_is_continuous_and_beach_policy_is_unchanged() -> anyhow::Result<()> {
	let beach = lake(Vec2::ZERO, 30.0, 30.0);
	let mut cliff = beach.clone();
	cliff.params.rim.minimum_containment = true;
	for x in [30.0, 30.001, 31.0, 37.0, 40.0, 49.0] {
		let p = Vec2::new(x, 0.0);
		assert!(HydroNode::elevation_blend(&[&cliff], 100.0, p) >= 100.0);
	}
	let inside = HydroNode::elevation_blend(&[&cliff], 100.0, Vec2::new(29.999, 0.0));
	let outside = HydroNode::elevation_blend(&[&cliff], 100.0, Vec2::new(30.001, 0.0));
	assert!((inside - outside).abs() < 0.001, "cliff shore {inside} -> {outside}");
	assert!(HydroNode::elevation_blend(&[&beach], 100.0, Vec2::new(32.0, 0.0)) < 40.0);
	Ok(())
}

#[test]
fn residual_island_survives_while_reserved_neck_and_outlet_stay_wet() -> anyhow::Result<()> {
	let mask = ResidualBackfill::ellipse(Vec2::new(0.0, 12.0), Vec2::splat(18.0), 1.0);
	let a = lake(Vec2::new(-24.0, 0.0), 35.0, 30.0).with_residual(mask.clone());
	let b = lake(Vec2::new(24.0, 0.0), 35.0, 30.0).with_residual(mask);
	let protected = reach(Vec2::new(-45.0, 0.0), Vec2::new(80.0, 0.0), [30.0, 30.0], 7.0)
		.with_backfill(HydroBackfill::Node(NodeBackfill {
			noise: RegionNoise::from_seed(45, 0.08, 100.0),
			fade: 3.0,
			add_only: true,
		}));
	let c = complex(vec![a, b, protected]);
	assert!(c.modify_elevation(80.0, 0.0, 12.0) > 60.0, "incoming ridge should survive");
	for i in -40..=75 {
		let x = i as f32;
		assert!(c.modify_elevation(80.0, x, 0.0) <= 28.0001, "channel sill at {x}");
	}
	Ok(())
}

#[test]
fn declared_support_contains_combined_warps_and_backfill() -> anyhow::Result<()> {
	let mut n = lake(Vec2::new(-20.0, 10.0), 25.0, 30.0);
	n.body_key = None;
	n.params.boundary_noise = Some(RegionNoise::from_seed_expand_only(1, 0.07, 35.0));
	n.params.rim_boundary_noise = Some(RegionNoise::from_seed(2, 0.06, 45.0));
	n.backfill = Some(HydroBackfill::Node(NodeBackfill {
		noise: RegionNoise::from_seed(9, 0.09, 6.0),
		fade: 80.0,
		add_only: true,
	}));
	if let HydroFootprint::Ellipse(e) = &mut n.primitive.footprint {
		e.radii = Vec2::new(100.0, 25.0);
		e.rotation = 0.7;
	}
	assert!(n.index_pad() >= 135.0);
	let bounds = n.correction_index_bounds();
	for edge in 0..4 {
		for i in 0..=200 {
			let t = i as f32 / 200.0;
			let p = match edge {
				0 => Vec2::new(bounds.min.x - 0.1, bounds.min.y + t * bounds.extent().y),
				1 => Vec2::new(bounds.max.x + 0.1, bounds.min.y + t * bounds.extent().y),
				2 => Vec2::new(bounds.min.x + t * bounds.extent().x, bounds.min.y - 0.1),
				_ => Vec2::new(bounds.min.x + t * bounds.extent().x, bounds.max.y + 0.1),
			};
			assert_eq!(HydroNode::elevation_blend(&[&n], 80.0, p), 80.0, "escaped at {p:?}");
		}
	}
	Ok(())
}

#[test]
fn adjacent_local_complexes_match_full_complex_and_reverse_order() -> anyhow::Result<()> {
	let nodes = vec![
		lake(Vec2::new(-25.0, 0.0), 35.0, 30.0).with_backfill(HydroBackfill::ExposedRim(
			RimBackfill { noise: RegionNoise::from_seed(27, 0.05, 8.0), band: 8.0, add_only: true },
		)),
		lake(Vec2::new(25.0, 0.0), 35.0, 30.0),
		reach(Vec2::new(-80.0, -10.0), Vec2::new(80.0, -10.0), [33.0, 27.0], 8.0),
	];
	let full = complex(nodes.clone());
	for bounds in
		[Bounds2::from_xz(-160.0, -160.0, 0.0, 160.0), Bounds2::from_xz(0.0, -160.0, 160.0, 160.0)]
	{
		let gathered = nodes
			.iter()
			.rev()
			.filter(|n| n.correction_intersects(bounds))
			.cloned()
			.collect();
		let local = HydroComplex::new(bounds, 91).with_hydro(gathered);
		for z in -120..=120 {
			let p = Vec2::new(0.0, z as f32);
			assert_eq!(local.surface_at(p.x, p.y), full.surface_at(p.x, p.y));
			assert!(
				(local.modify_elevation(60.0, p.x, p.y) - full.modify_elevation(60.0, p.x, p.y))
					.abs() < 1e-5
			);
			assert!(local.surface_gradient(p).distance(full.surface_gradient(p)) < 1e-5);
		}
	}
	Ok(())
}

#[test]
fn default_pockets_retain_nodes_and_interior_recipe_with_compact_owner_bounds() -> anyhow::Result<()>
{
	let bounds = Bounds2::from_xz(-320.0, -320.0, 320.0, 320.0);
	let mut covered = [false; 4];
	let mut interior_changed = [false; 4];
	for seed in 0..16 {
		let sets = [
			Lake::from_bounds_default(bounds, seed).map(|p| p.hydro_nodes()),
			Stream::from_bounds_default(bounds, seed).map(|p| p.hydro_nodes()),
			StreamsGraph::from_bounds_default(bounds, seed).map(|p| p.hydro_nodes()),
			Bog::from_bounds_default(bounds, seed).map(|p| p.hydro_nodes()),
		];
		for (kind, nodes) in sets.into_iter().enumerate() {
			let Some(nodes) = nodes else { continue };
			assert!(!nodes.is_empty(), "pocket {kind}, seed {seed} lost all nodes");
			covered[kind] = true;
			for node in nodes {
				assert!(node.inbounds(bounds));
				// Default stream endpoints can lie within the owner's final 4m;
				// choose a point explicitly inside the unchanged interior instead.
				let p = node
					.sample_point()
					.clamp(bounds.min + Vec2::splat(5.0), bounds.max - Vec2::splat(5.0));
				assert_eq!(node.support_weight(p), 1.0);
				interior_changed[kind] |=
					(HydroNode::elevation_blend(&[&node], 40.0, p) - 40.0).abs() > 0.001;
				let mut unbounded = node.clone();
				unbounded.support_bounds = None;
				assert_eq!(
					HydroNode::elevation_blend(&[&node], 40.0, p),
					HydroNode::elevation_blend(&[&unbounded], 40.0, p)
				);
				let outside = bounds.max + Vec2::ONE;
				assert_eq!(HydroNode::elevation_blend(&[&node], 40.0, outside), 40.0);
			}
		}
	}
	assert!(covered.into_iter().all(|v| v), "fixtures must exercise every default pocket author");
	assert!(
		interior_changed.into_iter().all(|v| v),
		"interior compatibility probes must exercise real correction, not just identity"
	);
	Ok(())
}

#[test]
fn support_fades_to_exact_identity_without_dropping_correction() -> anyhow::Result<()> {
	let n = lake(Vec2::ZERO, 30.0, 30.0)
		.with_support_bounds(Bounds2::from_xz(-40.0, -40.0, 40.0, 40.0));
	let edge = Vec2::new(40.0, 0.0);
	assert_eq!(HydroNode::elevation_blend(&[&n], 10.0, edge), 10.0);
	let near = HydroNode::elevation_blend(&[&n], 10.0, edge - Vec2::new(0.001, 0.0));
	assert!((near - 10.0).abs() < 1e-4);
	Ok(())
}

#[test]
fn narrow_reserved_channel_keeps_its_core_clearance() -> anyhow::Result<()> {
	let n = reach(Vec2::new(-20.0, 0.0), Vec2::new(20.0, 0.0), [30.0, 30.0], 1.0)
		.with_residual(ResidualBackfill::ellipse(Vec2::ZERO, Vec2::splat(50.0), 1.0));
	let h = HydroNode::elevation_blend(&[&n], 100.0, Vec2::ZERO);
	assert!(h <= 28.0001, "even a sub-grid channel reserves analytic core clearance: {h}");
	Ok(())
}

#[test]
fn inactive_connected_neighbor_cannot_change_pocket_blending() -> anyhow::Result<()> {
	let mut a = lake(Vec2::ZERO, 30.0, 30.0);
	a.body_key = None;
	let mut b = a.clone();
	b.primitive.elevation = HydroElevation::Radial(RadialBowl { surface: 30.0, center_depth: 8.5 });
	let distant = lake(Vec2::new(500.0, 0.0), 30.0, 30.0);
	let without = HydroNode::elevation_blend(&[&a, &b], 40.0, Vec2::ZERO);
	let with = HydroNode::elevation_blend(&[&a, &b, &distant], 40.0, Vec2::ZERO);
	assert_eq!(with, without);
	Ok(())
}

#[test]
fn compact_pocket_has_finite_positive_exterior_water_distance() -> anyhow::Result<()> {
	let n = lake(Vec2::new(30.0, 0.0), 30.0, 30.0)
		.with_support_bounds(Bounds2::from_xz(-40.0, -40.0, 40.0, 40.0));
	let c = complex(vec![n]);
	assert_eq!(c.surface_at(45.0, 0.0), None);
	let d = c.approximate_distance_to_carve(45.0, 0.0);
	assert!(d.is_finite() && d >= 5.0, "outside the leaf but inside the aggregate: {d}");
	Ok(())
}

#[test]
fn independent_reconstruction_preserves_debug_mesh_identity_and_flow_inputs() {
	let rebuild = || {
		complex(vec![
			lake(Vec2::new(-25.0, 0.0), 35.0, 30.0),
			reach(Vec2::new(-80.0, -10.0), Vec2::new(80.0, -10.0), [33.0, 27.0], 8.0),
		])
	};
	// Durham's mesh identity includes this Debug representation. Construct a
	// fresh index each time: cloning would copy the same randomized bucket order
	// and would not detect a cache miss after eviction/regeneration.
	let expected = format!("{:?}", rebuild().water_fill());
	for _ in 0..16 {
		assert_eq!(format!("{:?}", rebuild().water_fill()), expected);
	}
	let mut changed_flow = rebuild();
	changed_flow.hydrology[1].contributing_area *= 2.0;
	assert_ne!(
		format!("{:?}", changed_flow.water_fill()),
		expected,
		"removing derived buckets must still retain authoritative flow inputs"
	);
}

#[test]
fn restored_shore_receives_one_deposit_inside_an_overlapping_lake() {
	let level = 30.0;
	let shore = HydroBackfill::ExposedRim(RimBackfill {
		noise: RegionNoise::from_seed(42, 0.05, 2.0),
		band: 12.0,
		add_only: true,
	});
	let bowl = |x| {
		lake(Vec2::new(x, 0.0), 100.0, level)
			.with_residual(ResidualBackfill::ellipse(Vec2::ZERO, Vec2::splat(100.0), 1.0))
			.with_backfill(shore.clone())
	};
	let a = bowl(-10.0);
	let b = bowl(10.0);
	let mut peak = 0.0_f32;
	for x in -12..=12 {
		let p = Vec2::new(x as f32, 3.0);
		let single = HydroNode::elevation_blend(&[&a], level, p);
		let both = HydroNode::elevation_blend(&[&a, &b], level, p);
		peak = peak.max(both - level);
		assert!((single - both).abs() < 1e-4);
		for incoming in [level - 4.0, level + 4.0] {
			let restored = HydroNode::elevation_blend(&[&a, &b], incoming, p);
			assert!((restored - incoming).abs() < 1e-4);
		}
	}
	assert!(peak > 0.1, "interior waterline received no gravel");
}
