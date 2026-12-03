//! Deterministic, authored-species review fixtures for issue #1670.
//!
//! Both arms grow the same recipe; the legacy arm uses the actual GLB/material
//! scene path. No replacement trees or primitive proxy meshes enter this fixture.

use bevy::prelude::*;
use chico::{
	ChicoGroveHost, ForestGroveKind, ForestGroveRecipe, ForestGroveTile, ForestLayer,
	GroveGpuVisuals,
};
use lod::{LodSceneLevel, lod_ref::LodRef};
use std::collections::BTreeMap;
use vegetation_components::scene_children;
use vegetation_groves::{AuthoredGrovePlant, FlatTerrainSample, GroveExtent};

use crate::{
	capture::{CaptureScene, CaptureShot},
	world::WorldForest,
};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PilotGrove {
	Palm,
	Jungle,
	Temperate,
	Mixed,
}

impl PilotGrove {
	pub fn tiles(self) -> Vec<(ForestGroveKind, Vec3)> {
		match self {
			Self::Palm => vec![(ForestGroveKind::PalmShade, Vec3::ZERO)],
			Self::Jungle => vec![(ForestGroveKind::JungleMassives, Vec3::new(1600.0, 0.0, 1800.0))],
			Self::Temperate => vec![(ForestGroveKind::TemperateLowerMassives, Vec3::ZERO)],
			Self::Mixed => vec![
				(ForestGroveKind::JungleMassives, Vec3::new(1600.0, 0.0, 1800.0)),
				(ForestGroveKind::PalmShade, Vec3::new(1700.0, 0.0, 1800.0)),
				(ForestGroveKind::TemperateLowerMassives, Vec3::new(1600.0, 0.0, 1900.0)),
				(ForestGroveKind::Orchard, Vec3::new(1700.0, 0.0, 1900.0)),
			],
		}
	}
}

pub fn grown_tile(kind: ForestGroveKind, origin: Vec3) -> ForestGroveTile {
	ForestGroveRecipe::uniform(
		kind,
		GroveExtent::new(origin, origin + Vec3::new(100.0, 1.0, 100.0)),
	)
	.grow(&FlatTerrainSample::default())
}

pub fn authored_plants(tile: &ForestGroveTile) -> Vec<AuthoredGrovePlant> {
	match tile {
		ForestGroveTile::PalmShade(g) => g.authored_plants(),
		ForestGroveTile::JungleMassives(g) => g.authored_plants(),
		ForestGroveTile::TemperateLowerMassives(g) => g.authored_plants(),
		_ => Vec::new(),
	}
}

#[derive(Resource, Default)]
pub struct PilotInventory(pub String);

pub fn spawn(world: &mut World, kind: PilotGrove, gpu: bool) {
	crate::scene::clear_patches(world);
	crate::world::prepare_pilot_ground(world, kind.tiles()[0].1 + Vec3::new(50.0, 0.0, 50.0));
	GroveGpuVisuals::admit(gpu);
	let mut inventory = String::from(
		"Recipe: ForestGroveRecipe::uniform; flat terrain; default cellular grove seed 1337; WORLD_FOREST_TREE_VARIANTS=32; 100m tiles.\n",
	);
	for (grove_kind, origin) in kind.tiles() {
		let generation_started = std::time::Instant::now();
		let tile = grown_tile(grove_kind, origin);
		let generation_ms = generation_started.elapsed().as_secs_f64() * 1000.0;
		let extraction_started = std::time::Instant::now();
		let plants = authored_plants(&tile);
		let extraction_ms = extraction_started.elapsed().as_secs_f64() * 1000.0;
		let mut species = BTreeMap::new();
		for plant in &plants {
			*species.entry((plant.species.label(), plant.varietal)).or_insert(0usize) += 1;
		}
		inventory.push_str(&format!(
			"{grove_kind:?} origin={origin:?} total={} inventory={species:?}\n",
			tile.plant_sites().len()
		));
		for (index, plant) in plants.iter().enumerate() {
			inventory.push_str(&format!(
				"  plant={index} species={} varietal={} placement={:?}\n",
				plant.species.label(),
				plant.varietal,
				plant.placement
			));
		}
		let collider_started = std::time::Instant::now();
		for plant in &plants {
			let shapes: Vec<_> = chico::authored_stick_collider_poses(&plant.sticks)
				.into_iter()
				.map(|(pose, radius, length)| {
					(
						pose.translation,
						pose.rotation,
						avian3d::prelude::Collider::capsule(radius, length),
					)
				})
				.collect();
			if !shapes.is_empty() {
				world.spawn((
					WorldForest,
					avian3d::prelude::RigidBody::Static,
					avian3d::prelude::Collider::compound(shapes),
					Transform::IDENTITY,
				));
			}
		}
		let collider_ms = collider_started.elapsed().as_secs_f64() * 1000.0;
		let catalog_started = std::time::Instant::now();
		let host = ChicoGroveHost::new(tile, ForestLayer::UpperCanopy);
		let catalog_ms = catalog_started.elapsed().as_secs_f64() * 1000.0;
		inventory.push_str(&format!("  one_time_generation_ms={generation_ms:.3} authored_extraction_ms={extraction_ms:.3} collider_construction_and_spawn_ms={collider_ms:.3} wrapper_catalog_build_ms={catalog_ms:.3}\n"));
		if gpu && host.gpu_visuals().replaces_kits() {
			if let Some(grove) = host.gpu_visuals().trees.clone() {
				let field = &grove.0;
				let allocated = field.plants.capacity()
					* std::mem::size_of::<vegetation_tree_field::PlantDescriptor>()
					+ field.branches.capacity()
						* std::mem::size_of::<vegetation_tree_field::BranchDescriptor>()
					+ field.leaves.capacity()
						* std::mem::size_of::<vegetation_tree_field::LeafDescriptor>();
				inventory.push_str(&format!("  cpu_descriptor_vec_capacity_B={allocated} logical_descriptor_B={} gpu_allocation_and_admission_receipt=paired_stats_file\n", field.upload_bytes()));
				world.spawn((
					WorldForest,
					Name::new(format!("pilot-{grove_kind:?}-catalog")),
					grove,
				));
			}
		} else {
			spawn_legacy(world, &host.tile);
		}
	}
	GroveGpuVisuals::admit(false);
	world.insert_resource(PilotInventory(inventory));
}

pub(crate) fn spawn_legacy(world: &mut World, tile: &ForestGroveTile) {
	let transform = Transform::IDENTITY;
	let bounds = bevy::shape::Aabb3d::from_min_max(Vec3::ZERO, Vec3::ZERO);
	let lod = LodRef {
		entity: Entity::PLACEHOLDER,
		previous_transform: &transform,
		current_transform: &transform,
		bounds: &bounds,
	};
	// Grove VegetationComponents is intentionally empty at High: the production
	// path lazily composes plants through scene_chunks_with_level instead.
	let children = tile
		.scene_chunks_with_level(&lod, LodSceneLevel::High)
		.into_primitives()
		.into_iter()
		.map(|(_, scene)| scene)
		.collect();
	world.commands().spawn_scene(scene_children(children)).insert((
		WorldForest,
		crate::kit::KitPreview,
		Name::new("pilot-authored-legacy"),
	));
}

/// The close-up tracks a real generated palm / Sope's Banyan, never a recipe promise.
/// Edge, interior and far poses are fixed world coordinates shared by both arms.
pub fn pose(shot: &CaptureShot) -> (Vec3, Vec3) {
	let CaptureScene::Pilot(kind) = shot.scene else { return (shot.camera, shot.look_at) };
	if !["-close-", "-mid-", "-far-", "-structure-"]
		.iter()
		.any(|part| shot.name.contains(part))
	{
		let offset = kind.tiles()[0].1;
		return (shot.camera + offset, shot.look_at + offset);
	}
	let (grove_kind, origin) = kind.tiles()[0];
	let tile = grown_tile(grove_kind, origin);
	let Ok(catalog) = chico::AuthoredGroveCatalog::from_tile(
		&tile,
		&vegetation_tree_field::TreeFieldSettings::default(),
	) else {
		return (shot.camera + origin, shot.look_at + origin);
	};
	if shot.name.contains("-mid-") || shot.name.contains("-far-") {
		let distance = if shot.name.contains("-mid-") { 460.0 } else { 650.0 };
		let bounds = catalog.field.bounds;
		let min = Vec3::new(bounds.min.x, bounds.min.y.max(origin.y), bounds.min.z);
		let center = (min + bounds.max) * 0.5;
		let camera = Vec3::new(
			center.x,
			(center.y + (bounds.max.y - min.y) * 0.2).max(40.0),
			bounds.min.z - distance,
		);
		return (camera, center);
	}
	let selected = catalog.plants.iter().position(|plant| {
		let label = plant.species.label().to_ascii_lowercase();
		match kind {
			PilotGrove::Palm => label.contains("palm"),
			PilotGrove::Jungle => label.contains("sope"),
			_ => true,
		}
	});
	let Some(plant) = selected.and_then(|index| catalog.field.plants.get(index)) else {
		return (shot.camera + origin, shot.look_at + origin);
	};
	if shot.name.contains("-structure-") {
		return (plant.root + Vec3::new(50.0, 25.0, 60.0), plant.root + Vec3::new(0.0, 60.0, 0.0));
	}
	// The node LOD bounds are deliberately conservative cubes. Frame the exact
	// authored descriptor bounds instead, and exclude underground descending
	// roots from camera framing (the source geometry remains unchanged).
	let mut min = plant.aabb_min;
	let max = plant.aabb_max;
	min.y = min.y.max(plant.root.y);
	let center = (min + max) * 0.5;
	let extent = (max - min).max_element().max(8.0);
	let offset = if kind == PilotGrove::Jungle {
		Vec3::new(0.45, 0.15, 0.65)
	} else {
		Vec3::new(0.85, 0.2, 1.1)
	};
	(center + offset * extent, center)
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	#[ignore = "fixture discovery; pinned coordinates are checked separately"]
	fn scout_pilot_inventory() {
		for (kind, origin) in [
			(ForestGroveKind::PalmShade, Vec3::new(1700.0, 0.0, 1800.0)),
			(ForestGroveKind::TemperateLowerMassives, Vec3::new(1600.0, 0.0, 1900.0)),
			(ForestGroveKind::Orchard, Vec3::new(1700.0, 0.0, 1900.0)),
		] {
			let tile = grown_tile(kind, origin);
			println!("MIXED {kind:?} origin={origin:?} count={}", tile.plant_sites().len());
		}

		for (kind, required) in [
			(ForestGroveKind::PalmShade, 2usize),
			(ForestGroveKind::JungleMassives, 3),
			(ForestGroveKind::TemperateLowerMassives, 3),
		] {
			'search: for z in 0..20 {
				for x in 0..20 {
					let origin = Vec3::new(x as f32 * 100.0, 0.0, z as f32 * 100.0);
					let plants = authored_plants(&grown_tile(kind, origin));
					let species: std::collections::BTreeSet<_> =
						plants.iter().map(|p| p.species).collect();
					if species.len() == required {
						let mut inventory = BTreeMap::new();
						for plant in plants {
							*inventory
								.entry((plant.species.label(), plant.varietal))
								.or_insert(0) += 1;
						}
						println!("SCOUT {kind:?} origin={origin:?} inventory={inventory:?}");
						break 'search;
					}
				}
			}
		}
	}

	#[test]
	fn close_cameras_frame_above_ground_inside_grove_residency() -> anyhow::Result<()> {
		for shot in crate::capture::TREE_CAPTURE_SHOTS.iter().filter(|shot| {
			matches!(shot.scene, CaptureScene::Pilot(_)) && shot.name.ends_with("-close-gpu")
		}) {
			let CaptureScene::Pilot(kind) = shot.scene else { continue };
			let (grove_kind, origin) = kind.tiles()[0];
			let catalog = chico::AuthoredGroveCatalog::from_tile(
				&grown_tile(grove_kind, origin),
				&vegetation_tree_field::TreeFieldSettings::default(),
			)
			.map_err(anyhow::Error::msg)?;
			let (camera, look_at) = pose(shot);
			let bounds = catalog.field.bounds;
			let distance = camera.distance(camera.clamp(bounds.min, bounds.max));
			println!(
				"{} camera={camera:?} target={look_at:?} bounds={bounds:?} nearest_m={distance}",
				shot.name
			);
			assert!(camera.y > 0.0 && look_at.y > 0.0);
			assert!(distance < 1000.0, "close camera outside finite GPU residency");
		}
		Ok(())
	}

	#[test]
	fn distant_cameras_cross_actual_grove_detail_bands() -> anyhow::Result<()> {
		for shot in crate::capture::TREE_CAPTURE_SHOTS.iter().filter(|shot| {
			matches!(shot.scene, CaptureScene::Pilot(_))
				&& shot.name.ends_with("-gpu")
				&& (shot.name.contains("-mid-") || shot.name.contains("-far-"))
		}) {
			let CaptureScene::Pilot(kind) = shot.scene else { continue };
			let (grove_kind, origin) = kind.tiles()[0];
			let catalog = chico::AuthoredGroveCatalog::from_tile(
				&grown_tile(grove_kind, origin),
				&vegetation_tree_field::TreeFieldSettings::default(),
			)
			.map_err(anyhow::Error::msg)?;
			let bounds = catalog.field.bounds;
			let (camera, look_at) = pose(shot);
			let distance = camera.distance(camera.clamp(bounds.min, bounds.max));
			let (near, far) =
				if shot.name.contains("-mid-") { (416.0, 504.0) } else { (536.0, 984.0) };
			assert!(distance > near && distance < far, "{} nearest={distance}", shot.name);
			println!("{} camera={camera:?} target={look_at:?} nearest_m={distance}", shot.name);
		}
		Ok(())
	}

	#[test]
	fn mixed_fixture_contains_every_migrated_grove_and_legacy_orchard() {
		let tiles = PilotGrove::Mixed.tiles();
		assert_eq!(tiles.len(), 4);
		for (kind, origin) in tiles {
			assert!(!grown_tile(kind, origin).plant_sites().is_empty(), "empty mixed {kind:?}");
		}
	}

	#[test]
	fn demonstration_has_actual_palms_and_sopes_banyan() {
		let palms = authored_plants(&grown_tile(ForestGroveKind::PalmShade, Vec3::ZERO));
		let jungle = authored_plants(&grown_tile(
			ForestGroveKind::JungleMassives,
			Vec3::new(1600.0, 0.0, 1800.0),
		));
		let temperate =
			authored_plants(&grown_tile(ForestGroveKind::TemperateLowerMassives, Vec3::ZERO));
		assert!(palms.iter().any(|p| p.species.label().to_ascii_lowercase().contains("palm")));
		assert!(jungle.iter().any(|p| p.species.label().to_ascii_lowercase().contains("sope")));
		assert!(!temperate.is_empty());
		for (name, plants) in [("palm", palms), ("jungle", jungle), ("temperate", temperate)] {
			let mut inventory = BTreeMap::new();
			for plant in plants {
				*inventory.entry((plant.species.label(), plant.varietal)).or_insert(0) += 1;
			}
			println!("pilot-{name}: grove_seed=1337, tree_variants=32, inventory={inventory:?}");
		}
	}
}
