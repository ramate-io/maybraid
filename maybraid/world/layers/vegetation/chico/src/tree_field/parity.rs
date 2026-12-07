//! Integration coverage for the bounded species pilot and catalog re-entry.

use crate::grove::forest_world_sample;
use crate::{ChicoGroveHost, ForestGroveKind, ForestGroveRecipe, ForestLayer, GroveGpuVisuals};
use bevy::prelude::*;
use std::sync::Arc;
use vegetation_grass_field::GroveId;
use vegetation_groves::GroveExtent;
use vegetation_tree_field::{TreeCatalogOp, TreeGroveCatalog};

#[test]
fn mixed_recipe_identity_has_one_selected_catalog_and_keeps_nonselected_kits() -> anyhow::Result<()>
{
	let _lock = GroveGpuVisuals::lock_admission();
	GroveGpuVisuals::admit(true);
	let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(100.0, 1.0, 100.0));
	let world = forest_world_sample();
	let tiles: Vec<_> = [
		ForestGroveKind::PalmShade,
		ForestGroveKind::JungleMassives,
		ForestGroveKind::TemperateLowerMassives,
		ForestGroveKind::Orchard,
	]
	.into_iter()
	.map(|kind| ForestGroveRecipe::uniform(kind, extent).grow(&world))
	.collect();
	let expected: usize = tiles[..3].iter().map(|tile| tile.plant_sites().len()).sum();
	let hosts = ChicoGroveHost::for_tiles(&tiles, ForestLayer::LowerCanopy);
	let migrated: Vec<_> = hosts.iter().filter(|host| host.gpu_visuals().replaces_kits()).collect();
	assert_eq!(migrated.len(), 1);
	assert_eq!(hosts.len(), 2);
	let field = &migrated[0]
		.gpu_visuals()
		.trees
		.as_ref()
		.ok_or_else(|| anyhow::anyhow!("missing catalog"))?
		.0;
	assert_eq!(field.plants.len(), expected);
	assert!(field.plants.iter().all(|plant| plant.is_authored()));
	assert!(hosts.iter().any(|host| matches!(host.tile, crate::ForestGroveTile::Orchard(_))
		&& !host.gpu_visuals().replaces_kits()));
	GroveGpuVisuals::admit(false);
	let legacy = ChicoGroveHost::for_tiles(&tiles, ForestLayer::LowerCanopy);
	assert_eq!(legacy.len(), 4);
	assert!(legacy.iter().all(|host| !host.gpu_visuals().replaces_kits()));
	Ok(())
}

#[test]
fn authored_catalog_retirement_and_reentry_preserve_neighbor_and_descriptor_identity(
) -> anyhow::Result<()> {
	let _lock = GroveGpuVisuals::lock_admission();
	GroveGpuVisuals::admit(true);
	let world = forest_world_sample();
	let mut fields = Vec::new();
	for (index, kind) in [
		ForestGroveKind::PalmShade,
		ForestGroveKind::JungleMassives,
		ForestGroveKind::TemperateLowerMassives,
	]
	.into_iter()
	.enumerate()
	{
		let origin = if kind == ForestGroveKind::JungleMassives {
			Vec3::new(1600.0, 0.0, 1800.0)
		} else {
			Vec3::new(index as f32 * 100.0, 0.0, 0.0)
		};
		let tile = ForestGroveRecipe::uniform(
			kind,
			GroveExtent::new(origin, origin + Vec3::new(100.0, 1.0, 100.0)),
		)
		.grow(&world);
		let host = ChicoGroveHost::new(tile, ForestLayer::LowerCanopy);
		fields.push(Arc::clone(
			&host
				.gpu_visuals()
				.trees
				.as_ref()
				.ok_or_else(|| anyhow::anyhow!("selected grove failed admission: {kind:?}"))?
				.0,
		));
	}
	GroveGpuVisuals::admit(false);
	let mut catalog = TreeGroveCatalog::render();
	for (index, field) in fields.iter().enumerate() {
		let _ = catalog.apply(
			[TreeCatalogOp::Admit {
				id: GroveId(index as u64),
				field: Arc::clone(field),
				truncated_plants: 0,
			}],
			1,
		);
	}
	let initial_slots = (catalog.plant_slots(), catalog.branch_slots(), catalog.leaf_slots());
	let digest = fields[0].descriptor_digest();
	for _ in 0..3 {
		let _ = catalog.apply([TreeCatalogOp::Retire { id: GroveId(0) }], 1);
		assert_eq!(catalog.live_grove_count(), 2);
		assert!(!catalog.contains(GroveId(0)));
		assert!(Arc::ptr_eq(
			catalog.source(GroveId(1)).ok_or_else(|| anyhow::anyhow!("neighbor retired"))?,
			&fields[1]
		));
		let _ = catalog.apply(
			[TreeCatalogOp::Admit {
				id: GroveId(0),
				field: Arc::clone(&fields[0]),
				truncated_plants: 0,
			}],
			1,
		);
		assert_eq!(catalog.live_grove_count(), 3);
		assert_eq!(
			catalog
				.source(GroveId(0))
				.ok_or_else(|| anyhow::anyhow!("missing reentry"))?
				.descriptor_digest(),
			digest
		);
		assert_eq!(
			(catalog.plant_slots(), catalog.branch_slots(), catalog.leaf_slots()),
			initial_slots
		);
		let generation = catalog.generation;
		let _ = catalog.apply([], 1);
		assert_eq!(catalog.generation, generation);
		assert_eq!(catalog.last_write_bytes, 0);
		assert!(catalog.last_uploads.is_empty());
	}
	Ok(())
}
