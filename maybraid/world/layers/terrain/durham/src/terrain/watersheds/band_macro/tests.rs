use bevy::{math::Vec2, prelude::Vec3, shape::Aabb3d};
use procedural_common::Bounds2;
use terrain_stamps::{Region2D, RegionAffineModulation, StampModulation, StampSet};
use terrain_watersheds::{
	BasinFeatureKind, Ellipse, HydroComplex, HydroElevation, HydroFootprint, HydroNode,
	HydroParams, HydroPrimitive, RadialBowl, ResidualBackfill,
};

use crate::terrain::watersheds::{
	BasinFeatureCell, PocketWatersHighPass, PocketWatersLowPass, WatershedConfigs,
};

fn fixture() -> anyhow::Result<PocketWatersLowPass> {
	let cell = Aabb3d::from_min_max(Vec3::new(0.0, -1000.0, 0.0), Vec3::splat(1000.0));
	let mut config = WatershedConfigs::default();
	config.low_pass.likelihood = 1.0;
	config.low_pass.stream_frac = 0.0;
	config.low_pass.streams_graph_frac = 0.0;
	config.low_pass.bog_frac = 0.0;
	config.low_pass.lake.centroid_jitter = 0.0;
	config.low_pass.lake.rotation_amp = 0.0;
	config.low_pass.lake.water_scale = 0.4;
	config.low_pass.lake.water_scale_min = 0.4;
	let pocket = PocketWatersLowPass::author(cell, &config, &|_, _| 40.0);
	anyhow::ensure!(!pocket.authored.is_empty() && !pocket.hydro_nodes().is_empty());
	let bounds = Bounds2::from_xz(0.0, 0.0, 1000.0, 1000.0);
	anyhow::ensure!(pocket.hydro_nodes().iter().all(|node| node.inbounds(bounds)));
	Ok(pocket)
}

fn node(center: Vec2, radius: f32, pad: f32) -> HydroNode {
	let mut params = HydroParams::default();
	params.rim.width = 0.0;
	params.apron.width = 0.0;
	params.shore_blend = 0.0;
	params.rim_apron_blend = 0.0;
	HydroNode::new(
		HydroPrimitive {
			footprint: HydroFootprint::Ellipse(Ellipse {
				center,
				radii: Vec2::splat(radius),
				rotation: 0.0,
			}),
			elevation: HydroElevation::Radial(RadialBowl { surface: 35.0, center_depth: 10.0 }),
			influence_pad: 0.0,
		},
		params,
		pad,
	)
}

fn feature(cell: Aabb3d, nodes: Vec<HydroNode>) -> BasinFeatureCell {
	BasinFeatureCell {
		cell,
		stamps: StampSet::empty(),
		nodes,
		falls: Vec::new(),
		body_key: 1,
		slot: 0,
		kind: BasinFeatureKind::Lake,
	}
}

#[test]
fn unrelated_leaf_corner_keeps_authored_pocket_in_both_bands() -> anyhow::Result<()> {
	let mut pocket = fixture()?;
	let before = format!("{:?}", pocket.authored);
	let corner = feature(pocket.cell, vec![node(Vec2::splat(5.0), 2.0, 0.0)]);
	let bounds = Bounds2::from_xz(0.0, 0.0, 1000.0, 1000.0);
	assert!(corner.nodes[0].correction_intersects(bounds), "old leaf check rejected this");
	assert!(pocket
		.hydro_nodes()
		.iter()
		.all(|n| { !corner.nodes[0].correction_intersects(n.correction_index_bounds()) }));
	let mut high = PocketWatersHighPass {
		cell: pocket.cell,
		band: crate::terrain::watersheds::leaf_kind::WatershedBandPass::High,
		authored: pocket.authored.clone(),
	};
	pocket.suppress_major_conflicts([&corner]);
	high.suppress_major_conflicts([&corner]);
	assert_eq!(format!("{:?}", pocket.authored), before);
	assert_eq!(format!("{:?}", high.authored), before);
	Ok(())
}

#[test]
fn overlapping_correction_apron_rejects_the_whole_pocket() -> anyhow::Result<()> {
	let mut pocket = fixture()?;
	let support = pocket.hydro_nodes()[0].correction_index_bounds();
	let major = node(Vec2::new(support.max.x + 10.0, support.center().y), 2.0, 20.0);
	assert!(major.primitive.aabb().0.x > support.max.x, "wet footprints are disjoint");
	assert!(major.correction_intersects(support), "correction aprons still conflict");
	let major = feature(pocket.cell, vec![major]);
	pocket.suppress_major_conflicts([&major]);
	assert!(pocket.authored.is_empty());
	assert!(pocket.hydro_nodes().is_empty());
	Ok(())
}

#[test]
fn full_lake_residual_rejects_pockets_even_in_dry_interior() -> anyhow::Result<()> {
	let mut pocket = fixture()?;
	let center = Vec2::splat(500.0);
	let lake = node(center, 800.0, 0.0).with_residual(ResidualBackfill::ellipse(
		center,
		Vec2::splat(2000.0),
		1.0,
	));
	let hydro = HydroComplex::new(Bounds2::from_xz(0.0, 0.0, 1000.0, 1000.0), 42)
		.with_hydro(vec![lake.clone()]);
	assert!(hydro.modify_elevation(40.0, center.x, center.y) > 35.0);
	let major = feature(pocket.cell, vec![lake]);
	pocket.suppress_major_conflicts([&major]);
	assert!(pocket.authored.is_empty());
	Ok(())
}

#[test]
fn grade_only_overlap_and_discovery_order_do_not_change_the_decision() -> anyhow::Result<()> {
	let pocket = fixture()?;
	let mut grade = feature(pocket.cell, Vec::new());
	grade
		.stamps
		.modulations
		.push(StampModulation::Affine(RegionAffineModulation::new(
			Region2D::Ellipse(terrain_stamps::EllipseRegion {
				center: Vec2::splat(500.0),
				radii: Vec2::splat(450.0),
				rotation: 0.0,
			}),
			1.0,
			-20.0,
			0.0,
			25.0,
		)));
	// The pocket fixture's surveyed 40 m surface is already the composed grade.
	assert_eq!(grade.stamps.apply_elevation(60.0, 500.0, 500.0), 40.0);
	let corner = feature(pocket.cell, vec![node(Vec2::splat(5.0), 2.0, 0.0)]);
	let distant = feature(pocket.cell, vec![node(Vec2::splat(2000.0), 2.0, 0.0)]);
	let before = format!("{:?}", pocket.authored);
	let mut narrow = pocket.clone();
	narrow.suppress_major_conflicts([&grade, &corner]);
	let mut wide = pocket;
	wide.suppress_major_conflicts([&distant, &corner, &grade]);
	assert_eq!(format!("{:?}", narrow.authored), before);
	assert_eq!(format!("{:?}", wide.authored), before);
	Ok(())
}
