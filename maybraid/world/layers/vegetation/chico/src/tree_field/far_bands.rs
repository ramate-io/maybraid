//! Species silhouettes must survive internal GPU detail-band changes.

use super::owner_settings;
use crate::grove::forest_world_sample;
use crate::{ChicoGroveHost, ForestGroveKind, ForestGroveRecipe, ForestLayer, GroveGpuVisuals};
use bevy::camera::CameraProjection;
use bevy::prelude::*;
use std::collections::HashSet;
use std::sync::Arc;
use vegetation_grass_field::{GroveId, GroveVisibleSpan};
use vegetation_groves::GroveExtent;
use vegetation_shaders::wesl::{GrassViewUniform, LodThresholds};
use vegetation_tree_field::{TreeCatalogOp, TreeGroveCatalog, TreeSelector};

fn look_view(origin: Vec3, target: Vec3, thresholds: LodThresholds) -> GrassViewUniform {
	let view_from_world = Transform::from_translation(origin)
		.looking_at(target, Vec3::Y)
		.to_matrix()
		.inverse();
	let projection = PerspectiveProjection {
		fov: 1.0,
		aspect_ratio: 16.0 / 9.0,
		near: 0.1,
		far: 2500.0,
		..Default::default()
	};
	let clip = projection.get_clip_from_view() * view_from_world;
	GrassViewUniform {
		clip_from_world: clip,
		world_from_clip: clip.inverse(),
		world_position: origin.extend(0.0),
		prev_world_position: origin.extend(0.0),
		resolution: Vec4::new(1920.0, 1080.0, 1.0, 0.0),
		wind: Vec4::new(0.0, 0.0, 0.0, 0.0),
		lod_distances: Vec4::new(0.0, thresholds.near_m, thresholds.mid_m, thresholds.card_m),
		lod_density: Vec4::new(
			thresholds.near_density,
			thresholds.mid_density,
			thresholds.card_density,
			thresholds.min_height_px,
		),
		counts: Vec4::new(0.0, 262_144.0, 0.0, 0.0),
		light_direction: Vec4::new(0.4, 0.8, 0.3, 0.0),
	}
}

#[test]
fn authored_palms_and_banyans_keep_connected_silhouettes_as_geometry_drops() -> anyhow::Result<()> {
	let _lock = GroveGpuVisuals::lock_admission();
	GroveGpuVisuals::admit(true);
	let world = forest_world_sample();

	for kind in [
		ForestGroveKind::PalmShade,
		ForestGroveKind::JungleMassives,
		ForestGroveKind::TemperateLowerMassives,
	] {
		let origin = if kind == ForestGroveKind::JungleMassives {
			Vec3::new(1600.0, 0.0, 1800.0)
		} else {
			Vec3::ZERO
		};
		let extent = GroveExtent::new(origin, origin + Vec3::new(100.0, 1.0, 100.0));
		let host = ChicoGroveHost::new(
			ForestGroveRecipe::uniform(kind, extent).grow(&world),
			ForestLayer::LowerCanopy,
		);
		let field = &host
			.gpu_visuals()
			.trees
			.as_ref()
			.ok_or_else(|| anyhow::anyhow!("failed admission: {kind:?}"))?
			.0;
		assert!(!field.branches.is_empty());
		assert!(!field.leaves.is_empty());
		let mut catalog = TreeGroveCatalog::default();
		let _ = catalog.apply(
			[TreeCatalogOp::Admit {
				id: GroveId(1),
				field: Arc::clone(field),
				truncated_plants: 0,
			}],
			1,
		);
		let record = catalog
			.live_records()
			.next()
			.ok_or_else(|| anyhow::anyhow!("missing grove record"))?
			.1;
		// The entire silhouette must fit. A fixed camera 65 m from a
		// 200 m tree can legitimately cull a parent outside the frustum
		// while a child crosses into view.
		let center = (field.bounds.min + field.bounds.max) * 0.5;
		let half = (field.bounds.max - field.bounds.min) * 0.5;
		let fit = half.z + half.y.max(half.x * 9.0 / 16.0) / 0.5_f32.tan();
		let near = fit.max(65.0);
		let mut near_triangles = 0;
		for (lod, distance) in [(0, near), (1, near + 140.), (2, near + 810.)] {
			let selector = TreeSelector::from_view(
				look_view(center - distance * Vec3::Z, center, LodThresholds::grove_tree()),
				&owner_settings(),
			);
			let span = GroveVisibleSpan {
				branch_off: record.branch_off,
				branch_count: record.branch_count,
				leaf_off: record.leaf_off,
				leaf_count: record.leaf_count,
				lod,
			};
			let lists = selector.compact_catalog(&catalog, Some(&[span]));
			assert_eq!(record.branch_off, 0);
			assert_eq!(record.leaf_off, 0);
			assert!(selector.pruning_preserves_parents(&field.plants, &field.branches, &lists));
			assert_eq!(lists.wood_overflow, [0; 3]);
			assert_eq!(lists.foliage_overflow, [0; 3]);
			let wood: HashSet<_> = lists.wood.iter().flatten().copied().collect();
			let leaves: HashSet<_> = lists.foliage.iter().flatten().copied().collect();
			for plant in &field.plants {
				if plant.branch_count > 0 {
					assert!(
						wood.contains(&plant.branch_offset),
						"{kind:?} band {lod}: missing trunk"
					);
				}
				if plant.leaf_count > 0 {
					assert!(
						leaves.contains(&plant.leaf_offset),
						"{kind:?} band {lod}: missing crown"
					);
				}
			}
			eprintln!(
				"{kind:?} {distance}m: wood {}/{}, foliage {}/{}, {} triangles",
				lists.submitted_wood,
				field.branches.len(),
				lists.submitted_foliage,
				field.leaves.len(),
				lists.triangle_count()
			);
			if lod == 0 {
				near_triangles = lists.triangle_count();
			} else if lod == 2 {
				assert!(lists.triangle_count() < near_triangles);
			}
			assert_eq!(selector.compact_catalog(&catalog, Some(&[])).submitted(), 0);
		}
	}
	GroveGpuVisuals::admit(false);
	Ok(())
}
