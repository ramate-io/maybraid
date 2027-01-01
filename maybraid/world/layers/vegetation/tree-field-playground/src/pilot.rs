//! Deterministic, authored-species review fixtures for issue #1670.
//!
//! Both arms grow the same recipe; the legacy arm uses the actual GLB/material
//! scene path. No replacement trees or primitive proxy meshes enter this fixture.

use bevy::prelude::*;
use chico::{ChicoGroveHost, ForestGroveKind, ForestGroveRecipe, ForestGroveTile, GroveGpuVisuals};
use lod::{lod_ref::LodRef, LodSceneLevel};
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
	PatchPalm,
	PatchJungle,
	PatchTemperate,
	PatchMixed,
	PatchConifer,
	PatchOrchard,
	PatchRiparian,
	PatchIntegrated,
	PatchGroundCover,
	StudyAncient,
	StudyConifer,
	StudyMeadow,
	StudyWilderness,
	StudySpiritual,
}

impl PilotGrove {
	pub const fn is_patch(self) -> bool {
		matches!(
			self,
			Self::PatchPalm
				| Self::PatchJungle
				| Self::PatchTemperate
				| Self::PatchMixed
				| Self::PatchConifer
				| Self::PatchOrchard
				| Self::PatchRiparian
				| Self::PatchIntegrated
				| Self::PatchGroundCover
				| Self::StudyAncient
				| Self::StudyConifer
				| Self::StudyMeadow
				| Self::StudyWilderness
				| Self::StudySpiritual
		)
	}

	pub const fn is_study(self) -> bool {
		matches!(
			self,
			Self::StudyAncient
				| Self::StudyConifer
				| Self::StudyMeadow
				| Self::StudyWilderness
				| Self::StudySpiritual
		)
	}

	pub fn footprint_m(self) -> i32 {
		self.tile_side() * 100
	}

	// A solid 600 m orchard alone exceeds a 128 MiB storage binding on
	// common adapters. Keep its authored density and show a 3x3 block.
	fn tile_side(self) -> i32 {
		match self {
			Self::PatchGroundCover
			| Self::StudyAncient
			| Self::StudyConifer
			| Self::StudyMeadow
			| Self::StudyWilderness
			| Self::StudySpiritual => 2,
			Self::PatchOrchard => 3,
			_ => 6,
		}
	}

	pub fn tiles(self) -> Vec<(ForestGroveKind, Vec3)> {
		if self.is_study() {
			let anchor = if self == Self::StudyAncient {
				Vec3::new(1600.0, 0.0, 1800.0)
			} else {
				Vec3::ZERO
			};
			return (0..2)
				.flat_map(|z| {
					(0..2).flat_map(move |x| {
						let origin = anchor + Vec3::new(x as f32 * 100.0, 0.0, z as f32 * 100.0);
						let kinds = match self {
							Self::StudyAncient => {
								vec![ForestGroveKind::JungleMassives, ForestGroveKind::CommonTufts]
							}
							Self::StudyConifer => {
								vec![
									ForestGroveKind::ConiferMassives,
									ForestGroveKind::ChristmasTaiga,
									ForestGroveKind::CommonTufts,
								]
							}
							Self::StudyMeadow => vec![
								ForestGroveKind::TemperateLowerMassives,
								ForestGroveKind::CommonTufts,
							],
							Self::StudyWilderness => vec![if (x + z) % 2 == 0 {
								ForestGroveKind::TallGrass
							} else {
								ForestGroveKind::MonsterGrass
							}],
							Self::StudySpiritual => {
								vec![
									ForestGroveKind::TemperateLowerMassives,
									ForestGroveKind::BraidGrass,
								]
							}
							_ => unreachable!("study handled above"),
						};
						kinds.into_iter().map(move |kind| (kind, origin))
					})
				})
				.collect();
		}
		if self == Self::PatchGroundCover {
			return (0..2)
				.flat_map(|z| {
					(0..2).flat_map(move |x| {
						let origin = Vec3::new(x as f32 * 100.0, 0.0, z as f32 * 100.0);
						[
							ForestGroveKind::RollingOaks,
							ForestGroveKind::CommonTufts,
							ForestGroveKind::SpottyBushes,
						]
						.map(|kind| (kind, origin))
					})
				})
				.collect();
		}
		if self.is_patch() {
			let anchor = if matches!(self, Self::PatchJungle | Self::PatchMixed) {
				Vec3::new(1400.0, 0.0, 1600.0)
			} else {
				Vec3::ZERO
			};
			let mut tiles: Vec<_> = (0..self.tile_side())
				.flat_map(|z| {
					(0..self.tile_side()).map(move |x| {
						let kind = match self {
							Self::PatchPalm => ForestGroveKind::PalmShade,
							Self::PatchJungle => ForestGroveKind::JungleMassives,
							Self::PatchTemperate => ForestGroveKind::TemperateLowerMassives,
							Self::PatchConifer => ForestGroveKind::ConiferMassives,
							Self::PatchOrchard => ForestGroveKind::Orchard,
							Self::PatchRiparian => ForestGroveKind::RiparianMix,
							Self::PatchIntegrated => [
								ForestGroveKind::RollingOaks,
								ForestGroveKind::ConiferSapling,
								ForestGroveKind::RiparianMix,
								ForestGroveKind::PalmShade,
								ForestGroveKind::Orchard,
								ForestGroveKind::Dryland,
							][((x / 2) + 3 * (z / 3)) as usize],
							// Four contiguous 300m quadrants retain their original recipe density.
							_ => match (x < 3, z < 3) {
								(true, true) => ForestGroveKind::JungleMassives,
								(false, true) => ForestGroveKind::PalmShade,
								(true, false) => ForestGroveKind::TemperateLowerMassives,
								(false, false) => ForestGroveKind::Orchard,
							},
						};
						(kind, anchor + Vec3::new(x as f32 * 100.0, 0.0, z as f32 * 100.0))
					})
				})
				.collect();
			if self == Self::PatchIntegrated {
				let cover: Vec<_> = tiles
					.iter()
					.flat_map(|(_, origin)| {
						[
							(ForestGroveKind::CommonTufts, *origin),
							(ForestGroveKind::SpottyBushes, *origin),
						]
					})
					.collect();
				tiles.extend(cover);
			}
			return tiles;
		}
		match self {
			Self::Palm => vec![(ForestGroveKind::PalmShade, Vec3::ZERO)],
			Self::Jungle => vec![(ForestGroveKind::JungleMassives, Vec3::new(1600.0, 0.0, 1800.0))],
			Self::Temperate => vec![(ForestGroveKind::TemperateLowerMassives, Vec3::ZERO)],
			Self::PatchPalm
			| Self::PatchJungle
			| Self::PatchTemperate
			| Self::PatchMixed
			| Self::PatchConifer
			| Self::PatchOrchard
			| Self::PatchRiparian
			| Self::PatchIntegrated
			| Self::PatchGroundCover
			| Self::StudyAncient
			| Self::StudyConifer
			| Self::StudyMeadow
			| Self::StudyWilderness
			| Self::StudySpiritual => {
				unreachable!("patch handled above")
			}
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
		_ => gpu_authored_plants(tile),
	}
}

/// GPU capture metadata/colliders must not materialize legacy palm frond samples.
/// Palms carry complete analytic frond controls and an empty sampled foliage IR.
pub fn gpu_authored_plants(tile: &ForestGroveTile) -> Vec<AuthoredGrovePlant> {
	match chico::AuthoredGroveCatalog::from_tile(tile, &chico::grove_gpu_owner_settings()) {
		Ok(catalog) => catalog.plants.to_vec(),
		Err(error) => {
			error!("authored capture inventory failed: {error}");
			Vec::new()
		}
	}
}

fn capture_plants(tile: &ForestGroveTile, gpu: bool) -> Vec<AuthoredGrovePlant> {
	if gpu {
		gpu_authored_plants(tile)
	} else {
		authored_plants(tile)
	}
}

#[derive(Resource, Default)]
pub struct PilotInventory(pub String);

/// Cached after spawning; switching between patch views does not regrow plants.
#[derive(Resource, Clone, Copy, Debug)]
pub struct PatchFixture {
	pub kind: PilotGrove,
	pub bounds: vegetation_tree_field::TreeBounds,
	pub expected_gpu_plants: usize,
	pub expected_gpu_catalogs: usize,
	pub expected_grass_catalogs: usize,
}

impl PatchFixture {
	/// Art edge views move to the perimeter for foreground crowns; ordinary
	/// patch views and full-patch art overviews preserve their original poses.
	pub fn art_pose(self, edge: bool) -> (Vec3, Vec3) {
		if self.kind == PilotGrove::PatchGroundCover {
			return (Vec3::new(25.0, 1.4, 25.0), Vec3::new(25.0, 1.4, 55.0));
		}
		// Repeatable sight lines through the fixed procedural tiles. The grass
		// overview stays inside its draw range. The distant woodland views
		// leave room for the tall crowns without framing empty AABB corners.
		match (self.kind, edge) {
			(PilotGrove::StudyWilderness, false) => {
				return (Vec3::new(84.0, 9.0, 66.0), Vec3::new(104.0, 1.0, 101.0))
			}
			(PilotGrove::StudyWilderness, true) => {
				return (Vec3::new(97.0, 1.7, 44.0), Vec3::new(101.0, 1.35, 64.0))
			}
			(PilotGrove::StudySpiritual, false) => {
				return (Vec3::new(35.0, 9.0, 43.0), Vec3::new(57.0, 4.0, 83.0));
			}
			(PilotGrove::StudySpiritual, true) => {
				return (Vec3::new(38.0, 1.7, 51.0), Vec3::new(55.0, 3.5, 82.0))
			}
			(PilotGrove::StudyConifer, true) => {
				return (Vec3::new(151.0, 1.7, 49.0), Vec3::new(168.0, 9.0, 78.0))
			}
			(PilotGrove::StudyConifer, false) => {
				return (Vec3::new(197.0, 64.0, -112.0), Vec3::new(130.0, 63.0, 89.0))
			}
			(PilotGrove::StudyMeadow, true) => {
				return (Vec3::new(117.0, 1.7, 19.0), Vec3::new(129.0, 5.0, 37.0))
			}
			(PilotGrove::StudyMeadow, false) => {
				return (Vec3::new(131.0, 16.0, -12.0), Vec3::new(97.0, 5.0, 85.0))
			}
			(PilotGrove::StudyAncient, true) => {
				return (Vec3::new(1620.0, 1.7, 1810.0), Vec3::new(1649.0, 17.0, 1860.0))
			}
			(PilotGrove::StudyAncient, false) => {
				return (Vec3::new(1245.0, 248.0, 2330.0), Vec3::new(1645.0, 160.0, 1850.0))
			}
			_ => {}
		}
		if !edge {
			return self.pose(false);
		}
		let min = Vec3::new(self.bounds.min.x, self.bounds.min.y.max(0.0), self.bounds.min.z);
		let center_x = (min.x + self.bounds.max.x) * 0.5;
		let target_height = ((self.bounds.max.y - min.y) * 0.4).clamp(8.0, 35.0);
		(
			Vec3::new(center_x, min.y + 4.5, min.z - 20.0),
			Vec3::new(center_x, min.y + target_height, min.z + 120.0),
		)
	}

	fn above_ground_corners(self) -> [Vec3; 8] {
		let min = Vec3::new(self.bounds.min.x, self.bounds.min.y.max(0.0), self.bounds.min.z);
		let max = self.bounds.max;
		std::array::from_fn(|index| {
			Vec3::new(
				if index & 1 == 0 { min.x } else { max.x },
				if index & 2 == 0 { min.y } else { max.y },
				if index & 4 == 0 { min.z } else { max.z },
			)
		})
	}

	pub fn pose(self, edge: bool) -> (Vec3, Vec3) {
		let min = Vec3::new(self.bounds.min.x, self.bounds.min.y.max(0.0), self.bounds.min.z);
		let max = self.bounds.max;
		let center = (min + max) * 0.5;
		let span = max - min;
		if edge {
			let margin = (span.x * 0.16).clamp(75.0, 220.0);
			let height = (span.y * 0.10).clamp(8.0, 35.0);
			return (
				Vec3::new(center.x, min.y + height, min.z - margin),
				Vec3::new(center.x, min.y + (span.y * 0.26).max(12.0), center.z),
			);
		}
		// Fit all eight corners in the actual view axes, including perspective
		// depth. A sphere fit wastes most of the image for broad, low groves.
		let direction = Vec3::new(0.22, 0.58, -1.0).normalize();
		let forward = -direction;
		let right = forward.cross(Vec3::Y).normalize();
		let up = right.cross(forward);
		let tan_vertical = (55.0_f32.to_radians() * 0.5).tan();
		let tan_horizontal = tan_vertical * (16.0 / 9.0);
		let distance = self
			.above_ground_corners()
			.into_iter()
			.map(|corner| {
				let point = corner - center;
				point.dot(direction)
					+ 1.08
						* (point.dot(right).abs() / tan_horizontal)
							.max(point.dot(up).abs() / tan_vertical)
			})
			.fold(1.0_f32, f32::max);
		(center + direction * distance, center)
	}

	pub fn drop_distance(self) -> f32 {
		let (camera, _) = self.pose(false);
		(camera.distance(self.bounds.min).max(camera.distance(self.bounds.max))
			+ (self.bounds.max - self.bounds.min).length()
			+ 1000.0)
			.max(4000.0)
	}
}

pub fn spawn(
	world: &mut World,
	kind: PilotGrove,
	gpu: bool,
	isolated_species: Option<&str>,
	wood_only: bool,
) {
	crate::scene::clear_patches(world);
	if !kind.is_patch() {
		crate::world::prepare_pilot_ground(world, kind.tiles()[0].1 + Vec3::new(50.0, 0.0, 50.0));
	}
	GroveGpuVisuals::admit(gpu);
	let mut bounds = vegetation_tree_field::TreeBounds::empty();
	let mut total_plants = 0usize;
	let mut expected_gpu_plants = 0usize;
	let mut expected_gpu_catalogs = 0usize;
	let mut expected_grass_catalogs = 0usize;
	let mut total_species = BTreeMap::new();
	let mut inventory = String::from(
		"Recipe: ForestGroveRecipe::uniform; flat terrain; default cellular grove seed 1337; WORLD_FOREST_TREE_VARIANTS=32; 100m tiles.\n",
	);
	for (grove_kind, origin) in kind.tiles() {
		let generation_started = std::time::Instant::now();
		let tile = grown_tile(grove_kind, origin);
		let generation_ms = generation_started.elapsed().as_secs_f64() * 1000.0;
		let extraction_started = std::time::Instant::now();
		let mut plants = capture_plants(&tile, gpu);
		if let Some(species) = isolated_species {
			plants = plants
				.into_iter()
				.filter(|plant| plant.species.label().to_ascii_lowercase().contains(species))
				.take(1)
				.collect();
			if plants.is_empty() {
				error!("isolated review requires actual {species} in {grove_kind:?}");
				GroveGpuVisuals::admit(false);
				world.write_message(AppExit::from_code(2));
				return;
			}
			inventory.push_str(&format!("isolation: source_grove_total={} rendered_plants=1 selected_species={species} original_pose_and_scale=true neighboring_plants_omitted=true\n", tile.plant_sites().len()));
		}
		let rendered_count =
			if isolated_species.is_some() { plants.len() } else { tile.plant_sites().len() };
		total_plants += rendered_count;
		expected_gpu_plants += plants.len();
		let extraction_ms = extraction_started.elapsed().as_secs_f64() * 1000.0;
		let mut species = BTreeMap::new();
		for plant in &plants {
			*species.entry((plant.species.label(), plant.varietal)).or_insert(0usize) += 1;
			*total_species.entry((plant.species.label(), plant.varietal)).or_insert(0usize) += 1;
		}
		inventory.push_str(&format!(
			"{grove_kind:?} origin={origin:?} total={} inventory={species:?}\n",
			rendered_count
		));
		for (index, plant) in plants.iter().enumerate() {
			inventory.push_str(&format!(
				"  plant={index} species={} varietal={} placement={:?} source_foliage_nodes={} analytic_frond_controls={}\n",
				plant.species.label(),
				plant.varietal,
                plant.placement,
                plant.foliage.len(),
                plant.fronds.as_ref().map_or(0, Vec::len),
            ));
		}
		let collider_started = std::time::Instant::now();
		for plant in &plants {
			let shapes: Vec<_> = chico::plant_collider_poses(plant)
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
		if let Some(species) = isolated_species {
			if wood_only {
				inventory.push_str(
					"material_study: wood_only=true foliage_omitted=true original_skeleton=true\n",
				);
				for plant in &mut plants {
					plant.foliage.clear();
					plant.fronds = None;
				}
			}
			let catalog = match chico::AuthoredGroveCatalog::from_authored_plants(
				plants,
				&chico::grove_gpu_owner_settings(),
			) {
				Ok(catalog) => catalog,
				Err(error) => {
					error!("isolated {species} catalog failed: {error}");
					GroveGpuVisuals::admit(false);
					world.write_message(AppExit::from_code(2));
					return;
				}
			};
			let catalog_ms = catalog_started.elapsed().as_secs_f64() * 1000.0;
			inventory.push_str(&format!("  one_time_generation_ms={generation_ms:.3} authored_extraction_ms={extraction_ms:.3} collider_construction_and_spawn_ms={collider_ms:.3} wrapper_catalog_build_ms={catalog_ms:.3}\n"));
			let accents: Vec<_> = catalog
				.field
				.leaves
				.iter()
				.filter(|leaf| leaf.geometry == vegetation_tree_field::LEAF_GEOMETRY_HANGING)
				.collect();
			let (mut min_length, mut max_length, mut min_width, mut max_width) =
				(f32::MAX, 0.0_f32, f32::MAX, 0.0_f32);
			for leaf in &accents {
				min_length = min_length.min(leaf.axis_y.length());
				max_length = max_length.max(leaf.axis_y.length());
				min_width = min_width.min(leaf.axis_x.length());
				max_width = max_width.max(leaf.axis_x.length());
			}
			if accents.is_empty() {
				min_length = 0.0;
				min_width = 0.0;
			}
			inventory.push_str(&format!("hanging_accents: geometry=6 count={} base_foliage={} length_range_m=({min_length},{max_length}) width_range_m=({min_width},{max_width})\n", accents.len(), catalog.field.leaves.len() - accents.len()));
			world.spawn((
				WorldForest,
				Name::new(format!("pilot-isolated-{species}")),
				vegetation_tree_field::TreeGrove(catalog.field),
			));
			continue;
		}
		let host = ChicoGroveHost::new(tile, grove_kind.gpu_layer());
		let catalog_ms = catalog_started.elapsed().as_secs_f64() * 1000.0;
		inventory.push_str(&format!("  one_time_generation_ms={generation_ms:.3} authored_extraction_ms={extraction_ms:.3} collider_construction_and_spawn_ms={collider_ms:.3} wrapper_catalog_build_ms={catalog_ms:.3}\n"));
		if gpu && host.gpu_visuals().replaces_kits() {
			for (index, patch) in host.gpu_visuals().grass_patches().enumerate() {
				let grass_bounds =
					patch.bounds(world.resource::<vegetation_grass_field::GrassFieldSettings>());
				bounds = bounds.union(vegetation_tree_field::TreeBounds {
					min: grass_bounds.min,
					max: grass_bounds.max,
				});
				expected_grass_catalogs += 1;
				inventory.push_str(&format!("  ground_cover: recipe={grove_kind:?} patch={index} source_sites={} gpu_tuft_expansion=true\n", patch.samples.len()));
				world.spawn((
					WorldForest,
					Name::new(format!("pilot-{grove_kind:?}-grass-{index}")),
					patch.clone(),
				));
			}
			if let Some(patch) = host.gpu_visuals().bushes.clone() {
				world.spawn((
					WorldForest,
					Name::new(format!("pilot-{grove_kind:?}-bushes")),
					patch,
				));
			}
			if let Some(grove) = host.gpu_visuals().trees.clone() {
				let field = &grove.0;
				bounds = bounds.union(field.bounds);
				expected_gpu_catalogs += 1;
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
	if kind.is_patch() && !bounds.is_empty() {
		// Include every authored tile footprint, including layered ground cover.
		for (_, origin) in kind.tiles() {
			bounds.min = bounds.min.min(origin);
			bounds.max = bounds.max.max(origin + Vec3::new(100.0, 0.0, 100.0));
		}
		let fixture = PatchFixture {
			kind,
			bounds,
			expected_gpu_plants,
			expected_gpu_catalogs,
			expected_grass_catalogs,
		};
		let drop = fixture.drop_distance();
		let center = (bounds.min + bounds.max) * 0.5;
		crate::world::prepare_pilot_ground_sized(
			world,
			Vec3::new(center.x, 0.0, center.z),
			Vec2::new(bounds.max.x - bounds.min.x, bounds.max.z - bounds.min.z)
				+ Vec2::splat(drop * 2.0),
		);
		inventory.push_str(&format!("patch_summary: tiles={} footprint_m={} total_plants={total_plants} selected_species={total_species:?} expected_gpu_plants={expected_gpu_plants} expected_gpu_catalogs={expected_gpu_catalogs} bounds={bounds:?} preview_drop_m={drop} non_benchmark=true\n", kind.tiles().len(), kind.tile_side() * 100));
		if kind.is_study() {
			let (camera, target) = fixture.art_pose(true);
			let forward = (target - camera).with_y(0.0).normalize_or(Vec3::Z);
			let position = camera + forward * 6.0 + forward.cross(Vec3::Y) * 2.0;
			let mesh = world.resource_mut::<Assets<Mesh>>().add(Cuboid::new(0.14, 1.8, 0.14));
			let material = world.resource_mut::<Assets<StandardMaterial>>().add(StandardMaterial {
				base_color: Color::srgb(0.8, 0.29, 0.09),
				perceptual_roughness: 0.85,
				..default()
			});
			world.spawn((
				WorldForest,
				Name::new("1.8m human-height calibration post"),
				Mesh3d(mesh),
				MeshMaterial3d(material),
				Transform::from_translation(Vec3::new(position.x, 0.9, position.z)),
			));
			inventory.push_str("study_scale_marker: height_m=1.8 width_m=0.14 terracotta_calibration_post=true nonvegetation=true player_eye_height_m=1.7\n");
		}
		inventory.push_str(&format!("expected_grass_catalogs={expected_grass_catalogs}\n"));
		world.insert_resource(fixture);
	} else {
		world.remove_resource::<PatchFixture>();
	}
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

/// Required geometry-6 evidence, selected from the actual Sope descriptor range.
#[derive(Clone, Copy, Debug)]
pub struct FringeView {
	pub camera: Vec3,
	pub target: Vec3,
	pub fov: f32,
	pub leaf_id: u32,
}

impl FringeView {
	fn select(
		plant: &vegetation_tree_field::PlantDescriptor,
		leaves: &[vegetation_tree_field::LeafDescriptor],
	) -> Result<Self, String> {
		Self::select_facing(plant, leaves, false)
	}

	fn select_facing(
		plant: &vegetation_tree_field::PlantDescriptor,
		leaves: &[vegetation_tree_field::LeafDescriptor],
		sunward: bool,
	) -> Result<Self, String> {
		let sun = Vec3::new(-0.60, 0.0, 0.80);
		let mut chosen: Option<(f32, Self)> = None;
		for leaf in leaves
			.iter()
			.filter(|leaf| leaf.geometry == vegetation_tree_field::LEAF_GEOMETRY_HANGING)
		{
			let (min, max) = leaf.world_kit_bounds();
			let center = (min + max) * 0.5;
			let span = (max - min).max_element().max(0.5);
			if sunward && (center - plant.root).dot(sun) <= 0.0 {
				continue;
			}
			for direction in [Vec3::X, -Vec3::X, Vec3::Z, -Vec3::Z] {
				if sunward && direction.dot(sun) < 0.5 {
					continue;
				}
				if (center - plant.root).dot(direction) < 0.0 {
					continue;
				}
				let boundary =
					if direction.x + direction.z > 0.0 { plant.aabb_max } else { plant.aabb_min };
				let exit_distance = (boundary - center).dot(direction).max(0.0);
				let score = exit_distance / span;
				let distance = (exit_distance + (span * 0.3).max(2.0)).max(span * 2.2);
				let view = Self {
					camera: center + direction * distance - Vec3::Y * span * 0.1,
					target: center + Vec3::Y * span * 0.18,
					fov: (2.0 * (span * 1.1 / distance).atan())
						.clamp(8.0_f32.to_radians(), 55.0_f32.to_radians()),
					leaf_id: leaf.leaf_id,
				};
				if chosen.as_ref().is_none_or(|(best, _)| score < *best) {
					chosen = Some((score, view));
				}
			}
		}
		chosen.map(|(_, view)| view).ok_or_else(|| {
			"Sope fringe capture requires a real geometry-6 hanging accent; none exists".into()
		})
	}

	pub fn from_source() -> Result<Self, String> {
		Self::from_source_facing(false)
	}

	pub fn for_shot(shot: &CaptureShot) -> Result<Self, String> {
		if shot.name == "art-sope-fringe-sunward-gpu" {
			Self::from_source_facing(true)
		} else {
			Self::from_source()
		}
	}

	fn from_source_facing(sunward: bool) -> Result<Self, String> {
		let (kind, origin) = PilotGrove::Jungle.tiles()[0];
		let catalog = chico::AuthoredGroveCatalog::from_tile(
			&grown_tile(kind, origin),
			&chico::grove_gpu_owner_settings(),
		)?;
		let index = catalog
			.plants
			.iter()
			.position(|plant| plant.species.label().to_ascii_lowercase().contains("sope"))
			.ok_or_else(|| "Sope fringe capture requires an actual Sope's Banyan".to_owned())?;
		let plant = &catalog.field.plants[index];
		let leaves = &catalog.field.leaves
			[plant.leaf_offset as usize..(plant.leaf_offset + plant.leaf_count) as usize];
		if sunward {
			Self::select_facing(plant, leaves, true)
		} else {
			Self::select(plant, leaves)
		}
	}
}

/// A sun-facing authored mass, viewed from outside the selected tree's bounds.
fn oak_surface_view(
	plant: &vegetation_tree_field::PlantDescriptor,
	leaves: &[vegetation_tree_field::LeafDescriptor],
) -> Option<(Vec3, Vec3)> {
	let direction = Vec3::new(-0.60, 0.0, 0.80);
	let leaf = leaves
		.iter()
		.filter(|leaf| {
			matches!(
				leaf.geometry,
				vegetation_tree_field::LEAF_GEOMETRY_BALL
					| vegetation_tree_field::LEAF_GEOMETRY_LAYERED_BALL
			)
		})
		.max_by(|a, b| {
			let (amin, amax) = a.world_kit_bounds();
			let (bmin, bmax) = b.world_kit_bounds();
			(-amin.x * 0.6 + amax.z * 0.8).total_cmp(&(-bmin.x * 0.6 + bmax.z * 0.8))
		})?;
	let (min, max) = leaf.world_kit_bounds();
	let center = (min + max) * 0.5;
	let extent = (max - min).max_element().max(0.5);
	let exit_x = (plant.aabb_min.x - center.x) / direction.x;
	let exit_z = (plant.aabb_max.z - center.z) / direction.z;
	let distance = (exit_x.min(exit_z) + extent * 0.6).max(extent * 2.8);
	Some((center + direction * distance + Vec3::Y * extent * 0.25, center))
}

/// The close-up tracks a real generated palm / Sope's Banyan, never a recipe promise.
/// Edge, interior and far poses are fixed world coordinates shared by both arms.
pub fn pose(shot: &CaptureShot) -> (Vec3, Vec3) {
	if shot.is_fringe() {
		// Capture setup validates this Result and exits before rendering if absent.
		// Never substitute an ordinary ball or a different species for the accent.
		return match FringeView::for_shot(shot) {
			Ok(view) => (view.camera, view.target),
			Err(error) => {
				error!("{error}");
				(shot.camera, shot.look_at)
			}
		};
	}
	let CaptureScene::Pilot(kind) = shot.scene else { return (shot.camera, shot.look_at) };
	if kind == PilotGrove::Mixed && shot.review_lighting {
		let tiles: Vec<_> = kind
			.tiles()
			.into_iter()
			.map(|(grove_kind, origin)| grown_tile(grove_kind, origin))
			.collect();
		if let Ok(catalog) =
			chico::AuthoredGroveCatalog::from_tiles(&tiles, &chico::grove_gpu_owner_settings())
		{
			let bounds = catalog.field.bounds;
			let min = Vec3::new(bounds.min.x, bounds.min.y.max(0.0), bounds.min.z);
			let center = (min + bounds.max) * 0.5;
			let extent = (bounds.max - min).max_element().max(8.0);
			return (center + Vec3::new(0.45, 0.3, 0.65) * extent, center);
		}
	}
	if !shot.name.starts_with("shadow-")
		&& !["-close-", "-mid-", "-far-", "-structure-", "-canopy-detail-", "-underside-", "-bark-"]
			.iter()
			.any(|part| shot.name.contains(part))
	{
		let offset = kind.tiles()[0].1;
		return (shot.camera + offset, shot.look_at + offset);
	}
	let (grove_kind, origin) = kind.tiles()[0];
	let tile = grown_tile(grove_kind, origin);
	let Ok(catalog) =
		chico::AuthoredGroveCatalog::from_tile(&tile, &chico::grove_gpu_owner_settings())
	else {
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
			PilotGrove::Palm if shot.name.contains("waialea") => label.contains("waialea"),
			PilotGrove::Palm if shot.name.contains("date") => label.contains("date"),
			PilotGrove::Palm => label.contains("palm"),
			PilotGrove::Jungle if shot.name.contains("honu") => label.contains("honu"),
			PilotGrove::Jungle => label.contains("sope"),
			PilotGrove::Temperate if shot.name.contains("oak") => label.contains("oak"),
			_ => true,
		}
	});
	let Some(plant) = selected.and_then(|index| catalog.field.plants.get(index)) else {
		return (shot.camera + origin, shot.look_at + origin);
	};
	if shot.name.contains("-bark-") {
		let branches = &catalog.field.branches
			[plant.branch_offset as usize..(plant.branch_offset + plant.branch_count) as usize];
		if let Some(branch) = branches
			.iter()
			.filter(|branch| branch.p0.y >= plant.root.y - 0.1)
			.max_by(|a, b| a.root_radius_m.total_cmp(&b.root_radius_m))
		{
			// The material study isolates the actual skeleton. Frame the
			// sunlit side where relief is resolved even for massive trunks.
			let mut center = branch.p0.lerp(branch.p2, 0.08);
			center.y = center.y.max(plant.root.y + 0.65);
			let distance = (branch.root_radius_m * 2.55).max(0.85);
			let direction = Vec3::new(-0.6, 0.0, 0.8);
			return (center + direction * distance, center);
		}
	}
	if shot.name.contains("-underside-") {
		// Keep the lens outside the exact crown footprint; Sope's source crown
		// is hundreds of metres wide, so a fixed root-relative offset is buried
		// in leaves. This low upward view exposes the crown's lower silhouette.
		let height = (plant.aabb_max.y - plant.root.y).max(4.0);
		let width = (plant.aabb_max.x - plant.aabb_min.x).max(4.0);
		let center = (plant.aabb_min + plant.aabb_max) * 0.5;
		return (
			Vec3::new(
				center.x + width * 0.18,
				plant.root.y + (height * 0.08).clamp(2.5, 18.0),
				plant.aabb_min.z - (width * 0.12).clamp(10.0, 90.0),
			),
			Vec3::new(center.x, plant.root.y + height * 0.4, center.z),
		);
	}
	if shot.name.starts_with("shadow-") {
		let height = (plant.aabb_max.y - plant.root.y).max(4.0);
		let extent = (plant.aabb_max - plant.aabb_min).max_element().max(height);
		return (
			plant.root + Vec3::new(0.85, 0.8, 1.1) * extent,
			plant.root + Vec3::Y * height * 0.2,
		);
	}
	if shot.name == "art-oak-canopy-detail-gpu" {
		let leaves = &catalog.field.leaves
			[plant.leaf_offset as usize..(plant.leaf_offset + plant.leaf_count) as usize];
		if let Some(view) = oak_surface_view(plant, leaves) {
			return view;
		}
		error!("oak surface fixture has no authored ball foliage");
	}
	if shot.name.contains("-canopy-detail-") {
		let leaves = &catalog.field.leaves
			[plant.leaf_offset as usize..(plant.leaf_offset + plant.leaf_count) as usize];
		let direction = Vec3::new(0.65, 0.0, 0.75);
		let front = leaves
			.iter()
			.filter_map(|leaf| {
				let (min, max) = leaf.world_kit_bounds();
				let center = (min + max) * 0.5;
				let extent = (max - min).max_element();
				(center.y > plant.root.y && extent.is_finite()).then_some((center, extent))
			})
			.max_by(|(a, _), (b, _)| a.dot(direction).total_cmp(&b.dot(direction)));
		if let Some((center, extent)) = front {
			return (center + Vec3::new(0.9, 0.3, 1.1) * extent.max(4.0) * 1.2, center);
		}
	}
	if shot.name.contains("-structure-") {
		if shot.review_lighting {
			// The original root-adjacent camera is inside Sope's immense crown.
			// Look beneath it from outside its exact footprint so connected wood
			// and groundward roots can be inspected without foreground leaf kits.
			let width = plant.aabb_max.x - plant.aabb_min.x;
			return (
				Vec3::new(
					plant.root.x + width * 0.2,
					plant.root.y + 25.0,
					plant.aabb_min.z - 100.0,
				),
				plant.root + Vec3::Y * 40.0,
			);
		}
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
	if shot.name.starts_with("art-oak-close-") || shot.name.starts_with("art-honu-close-") {
		// Fit the new individual views to all eight above-ground corners at
		// 55 degrees/16:9. Existing art/pilot close cameras stay intact.
		let direction = Vec3::new(0.65, 0.25, 1.0).normalize();
		let right = (-direction).cross(Vec3::Y).normalize();
		let up = right.cross(-direction);
		let tan_vertical = (55.0_f32.to_radians() * 0.5).tan();
		let mut distance = 1.0_f32;
		for x in [min.x, max.x] {
			for y in [min.y, max.y] {
				for z in [min.z, max.z] {
					let point = Vec3::new(x, y, z) - center;
					distance = distance.max(
						point.dot(direction)
							+ 1.08
								* (point.dot(right).abs() / (tan_vertical * 16.0 / 9.0))
									.max(point.dot(up).abs() / tan_vertical),
					);
				}
			}
		}
		return (center + direction * distance, center);
	}
	let offset = if kind == PilotGrove::Jungle {
		Vec3::new(0.45, 0.15, 0.65)
	} else if shot.review_lighting {
		Vec3::new(0.65, 0.2, 0.9)
	} else {
		Vec3::new(0.85, 0.2, 1.1)
	};
	(center + offset * extent, center)
}
/// Small isolated proof switch. The experimental world capability guard remains
/// unchanged until actual GPU cast/receive captures are reviewed.
pub fn apply_shadows(world: &mut World, enabled: bool) {
	world.insert_resource(if enabled {
		vegetation_components::CanopyShadowMode::Full
	} else {
		vegetation_components::CanopyShadowMode::Off
	});
	for mut sun in world
		.query_filtered::<&mut DirectionalLight, With<crate::capture::KeySun>>()
		.iter_mut(world)
	{
		sun.shadow_maps_enabled = enabled;
	}
	for mut fill in world
		.query_filtered::<&mut DirectionalLight, With<crate::capture::FillSky>>()
		.iter_mut(world)
	{
		fill.shadow_maps_enabled = false;
	}
}

/// Identical staged lighting for both review arms. The GPU visual treatment is
/// intentionally improved; this is a composition comparison, not pixel parity.
pub fn apply_review_lighting(world: &mut World, review: bool) {
	use std::f32::consts::PI;
	for (mut light, mut pose) in world
		.query_filtered::<(&mut DirectionalLight, &mut Transform), With<crate::capture::KeySun>>()
		.iter_mut(world)
	{
		light.illuminance = if review { 18_000.0 } else { 12_000.0 };
		light.color = Color::srgb(1.0, 0.94, if review { 0.86 } else { 0.82 });
		pose.rotation = if review {
			Quat::from_euler(EulerRot::XYZ, -PI / 4.0, -PI / 5.0, 0.0)
		} else {
			Quat::from_euler(EulerRot::XYZ, -PI / 3.2, PI / 5.0, 0.0)
		};
	}
	for (mut light, mut pose) in world
		.query_filtered::<(&mut DirectionalLight, &mut Transform), With<crate::capture::FillSky>>()
		.iter_mut(world)
	{
		light.illuminance = if review { 6_000.0 } else { 3_200.0 };
		light.color =
			if review { Color::srgb(0.75, 0.85, 1.0) } else { Color::srgb(0.55, 0.70, 1.0) };
		pose.rotation = Quat::from_euler(EulerRot::XYZ, PI / 5.0, -PI / 4.0, 0.0);
	}
	if let Some(mut ambient) = world.get_resource_mut::<GlobalAmbientLight>() {
		ambient.brightness = if review { 320.0 } else { 280.0 };
		ambient.color =
			if review { Color::srgb(0.82, 0.87, 0.95) } else { Color::srgb(0.72, 0.82, 0.95) };
	}
	if let Some(mut clear) = world.get_resource_mut::<ClearColor>() {
		clear.0 =
			if review { Color::srgb(0.65, 0.77, 0.85) } else { Color::srgb(0.62, 0.78, 0.92) };
	}
	let ground: Vec<_> = world
		.query::<(&Name, &MeshMaterial3d<StandardMaterial>)>()
		.iter(world)
		.filter(|(name, _)| name.as_str() == "world-forest-ground")
		.map(|(_, material)| material.0.clone())
		.collect();
	if let Some(mut materials) = world.get_resource_mut::<Assets<StandardMaterial>>() {
		for handle in ground {
			if let Some(mut material) = materials.get_mut(&handle) {
				material.base_color = if review {
					Color::srgb(0.28, 0.34, 0.20)
				} else {
					Color::srgb(0.42, 0.52, 0.32)
				};
			}
		}
	}
}

#[cfg(test)]
mod tests {
	#[test]
	fn surface_review_uses_actual_outer_oak_and_sunward_hanging_foliage() -> anyhow::Result<()> {
		for (kind, species) in [(PilotGrove::Temperate, "oak"), (PilotGrove::Jungle, "sope")] {
			let (grove_kind, origin) = kind.tiles()[0];
			let catalog = chico::AuthoredGroveCatalog::from_tile(
				&grown_tile(grove_kind, origin),
				&chico::grove_gpu_owner_settings(),
			)
			.map_err(anyhow::Error::msg)?;
			let index = catalog
				.plants
				.iter()
				.position(|plant| plant.species.label().to_ascii_lowercase().contains(species))
				.ok_or_else(|| anyhow::anyhow!("missing actual {species}"))?;
			let plant = &catalog.field.plants[index];
			let leaves = &catalog.field.leaves
				[plant.leaf_offset as usize..(plant.leaf_offset + plant.leaf_count) as usize];
			if species == "oak" {
				let (camera, target) = oak_surface_view(plant, leaves)
					.ok_or_else(|| anyhow::anyhow!("missing authored oak crown"))?;
				assert!(leaves
					.iter()
					.filter(|leaf| matches!(
						leaf.geometry,
						vegetation_tree_field::LEAF_GEOMETRY_BALL
							| vegetation_tree_field::LEAF_GEOMETRY_LAYERED_BALL
					))
					.any(|leaf| {
						let (min, max) = leaf.world_kit_bounds();
						target.distance((min + max) * 0.5) < 1e-3
					}));
				assert!(camera.x < plant.aabb_min.x || camera.z > plant.aabb_max.z);
				assert!(
					camera.x < target.x && camera.z > target.z,
					"view should face the current key light"
				);
			} else {
				let view =
					FringeView::select_facing(plant, leaves, true).map_err(anyhow::Error::msg)?;
				let leaf = leaves
					.iter()
					.find(|leaf| leaf.leaf_id == view.leaf_id)
					.ok_or_else(|| anyhow::anyhow!("missing selected fringe"))?;
				assert_eq!(leaf.geometry, vegetation_tree_field::LEAF_GEOMETRY_HANGING);
				let sun = Vec3::new(-0.60, 0.0, 0.80);
				let (min, max) = leaf.world_kit_bounds();
				assert!(((min + max) * 0.5 - plant.root).dot(sun) > 0.0);
				assert!((view.camera - view.target).normalize().dot(sun) > 0.5);
			}
		}
		Ok(())
	}
	#[test]
	fn fringe_review_requires_actual_hanging_geometry_and_clear_lens() -> anyhow::Result<()> {
		let (kind, origin) = PilotGrove::Jungle.tiles()[0];
		let tile = grown_tile(kind, origin);
		let source = gpu_authored_plants(&tile)
			.into_iter()
			.find(|plant| plant.species.label().to_ascii_lowercase().contains("sope"))
			.ok_or_else(|| anyhow::anyhow!("fixture requires an actual Sope"))?;
		let original_root = source.placement.translation;
		let isolated = chico::AuthoredGroveCatalog::from_authored_plants(
			vec![source],
			&chico::grove_gpu_owner_settings(),
		)
		.map_err(anyhow::Error::msg)?;
		assert_eq!(isolated.plants.len(), 1);
		assert_eq!(isolated.field.plants[0].root, original_root);
		let plant = &isolated.field.plants[0];
		assert!(
			FringeView::select(plant, &[]).is_err(),
			"missing accents must not become arbitrary foliage"
		);
		let view = FringeView::select(plant, &isolated.field.leaves).map_err(anyhow::Error::msg)?;
		let leaf = isolated
			.field
			.leaves
			.iter()
			.find(|leaf| {
				leaf.leaf_id == view.leaf_id
					&& leaf.geometry == vegetation_tree_field::LEAF_GEOMETRY_HANGING
			})
			.ok_or_else(|| anyhow::anyhow!("fringe must select actual geometry6"))?;
		assert!(
			view.camera.x < plant.aabb_min.x
				|| view.camera.x > plant.aabb_max.x
				|| view.camera.z < plant.aabb_min.z
				|| view.camera.z > plant.aabb_max.z
		);
		let (min, max) = leaf.world_kit_bounds();
		let forward = (view.target - view.camera).normalize();
		let right = forward.cross(Vec3::Y).normalize();
		let up = right.cross(forward);
		let tangent = (view.fov * 0.5).tan();
		for x in [min.x, max.x] {
			for y in [min.y, max.y] {
				for z in [min.z, max.z] {
					let point = Vec3::new(x, y, z) - view.camera;
					let depth = point.dot(forward);
					assert!(depth > 0.0 && point.dot(up).abs() < depth * tangent);
					assert!(point.dot(right).abs() < depth * tangent * 16.0 / 9.0);
				}
			}
		}
		println!(
			"fringe actual_geometry={} leaf_id={} span={:?} camera={:?} target={:?} fov_deg={}",
			leaf.geometry,
			leaf.leaf_id,
			max - min,
			view.camera,
			view.target,
			view.fov.to_degrees()
		);
		Ok(())
	}
	#[test]
	fn canopy_review_targets_actual_oak_and_banyans() -> anyhow::Result<()> {
		for (name, species) in [
			("art-oak-close-gpu", "oak"),
			("art-oak-underside-gpu", "oak"),
			("art-sope-underside-gpu", "sope"),
			("art-honu-close-gpu", "honu"),
		] {
			let shot = crate::capture::ART_CAPTURE_SHOTS
				.iter()
				.find(|shot| shot.name == name)
				.ok_or_else(|| anyhow::anyhow!("missing {name}"))?;
			let CaptureScene::Pilot(kind) = shot.scene else {
				anyhow::bail!("expected authored pilot");
			};
			let (grove_kind, origin) = kind.tiles()[0];
			let catalog = chico::AuthoredGroveCatalog::from_tile(
				&grown_tile(grove_kind, origin),
				&chico::grove_gpu_owner_settings(),
			)
			.map_err(anyhow::Error::msg)?;
			let index = catalog
				.plants
				.iter()
				.position(|plant| plant.species.label().to_ascii_lowercase().contains(species))
				.ok_or_else(|| anyhow::anyhow!("fixture has no actual {species}"))?;
			let plant = &catalog.field.plants[index];
			let (camera, target) = pose(shot);
			assert!(camera.y > plant.root.y && target.y > plant.root.y);
			if name.contains("underside") {
				let center = (plant.aabb_min + plant.aabb_max) * 0.5;
				assert!(
					(target.x - center.x).abs() < 1e-3 && (target.z - center.z).abs() < 1e-3,
					"underside camera must select the named species"
				);
				assert!(camera.z < plant.aabb_min.z, "underside lens must be outside crown");
				assert!(camera.y < target.y, "underside view must look upward");
			} else {
				let min = Vec3::new(
					plant.aabb_min.x,
					plant.aabb_min.y.max(plant.root.y),
					plant.aabb_min.z,
				);
				let max = plant.aabb_max;
				assert!(
					target.distance((min + max) * 0.5) < 1e-3,
					"camera must select the named species"
				);
				let forward = (target - camera).normalize();
				let right = forward.cross(Vec3::Y).normalize();
				let up = right.cross(forward);
				let tan_vertical = (55.0_f32.to_radians() * 0.5).tan();
				for x in [min.x, max.x] {
					for y in [min.y, max.y] {
						for z in [min.z, max.z] {
							let point = Vec3::new(x, y, z) - camera;
							let depth = point.dot(forward);
							assert!(depth > 0.0);
							assert!(point.dot(up).abs() <= depth * tan_vertical / 1.08 + 1e-3);
							assert!(
								point.dot(right).abs()
									<= depth * tan_vertical * 16.0 / 9.0 / 1.08 + 1e-3
							);
						}
					}
				}
			}
			println!(
				"{name} species={} camera={camera:?} target={target:?}",
				catalog.plants[index].species.label()
			);
		}
		Ok(())
	}

	#[test]
	fn study_recipes_keep_real_tiles_and_grass_only_wilderness() -> anyhow::Result<()> {
		use std::collections::BTreeSet;
		for kind in [
			PilotGrove::StudyAncient,
			PilotGrove::StudyConifer,
			PilotGrove::StudyMeadow,
			PilotGrove::StudyWilderness,
			PilotGrove::StudySpiritual,
		] {
			let tiles = kind.tiles();
			let origins: BTreeSet<_> =
				tiles.iter().map(|(_, origin)| (origin.x as i32, origin.z as i32)).collect();
			assert_eq!(origins.len(), 4);
			assert_eq!(kind.footprint_m(), 200);
			assert!(kind.is_patch());
			let mut woody = 0;
			let mut grass = 0;
			for (recipe, origin) in tiles {
				let tile = grown_tile(recipe, origin);
				grass += GroveGpuVisuals::grass_sites(&tile).len();
				let catalog = chico::AuthoredGroveCatalog::from_tile(
					&tile,
					&chico::grove_gpu_owner_settings(),
				)
				.map_err(anyhow::Error::msg)?;
				woody += catalog.plants.len();
			}
			assert!(grass > 0, "{kind:?} needs actual grass roots");
			if kind == PilotGrove::StudyWilderness {
				assert_eq!(woody, 0);
			} else if kind == PilotGrove::StudyConifer {
				assert!(woody > 10, "include a stand beneath the massive");
			} else {
				assert!(woody > 0, "{kind:?} needs real authored trees");
			}
		}
		let tiles = PilotGrove::StudyWilderness.tiles();
		assert_eq!(tiles.iter().filter(|(kind, _)| *kind == ForestGroveKind::TallGrass).count(), 2);
		assert_eq!(
			tiles.iter().filter(|(kind, _)| *kind == ForestGroveKind::MonsterGrass).count(),
			2
		);
		Ok(())
	}

	#[test]
	fn integrated_patch_keeps_distinct_layered_source_tiles() {
		let tiles = PilotGrove::PatchIntegrated.tiles();
		assert_eq!(tiles.len(), 108);
		let origins: std::collections::BTreeSet<_> =
			tiles.iter().map(|(_, p)| (p.x as i32, p.z as i32)).collect();
		assert_eq!(origins.len(), 36);
		assert_eq!(
			tiles.iter().filter(|(kind, _)| *kind == ForestGroveKind::CommonTufts).count(),
			36
		);
		assert_eq!(
			tiles.iter().filter(|(kind, _)| *kind == ForestGroveKind::SpottyBushes).count(),
			36
		);
		let kinds: std::collections::HashSet<_> = tiles.iter().map(|(kind, _)| *kind).collect();
		assert_eq!(kinds.len(), 8);
	}

	#[test]
	fn large_patch_sources_report_actual_inventory_and_bounds() -> anyhow::Result<()> {
		use std::collections::BTreeSet;
		for kind in [
			PilotGrove::PatchPalm,
			PilotGrove::PatchTemperate,
			PilotGrove::PatchJungle,
			PilotGrove::PatchMixed,
			PilotGrove::PatchConifer,
			PilotGrove::PatchOrchard,
			PilotGrove::PatchRiparian,
		] {
			let tiles = kind.tiles();
			let side = if kind == PilotGrove::PatchOrchard { 3 } else { 6 };
			let count = (side * side) as usize;
			assert_eq!(tiles.len(), count);
			let origins: BTreeSet<_> =
				tiles.iter().map(|(_, origin)| (origin.x as i32, origin.z as i32)).collect();
			assert_eq!(origins.len(), count);
			assert_eq!(
				origins
					.iter()
					.map(|p| p.0)
					.max()
					.zip(origins.iter().map(|p| p.0).min())
					.map(|(max, min)| max - min),
				Some((side - 1) * 100)
			);
			assert_eq!(
				origins
					.iter()
					.map(|p| p.1)
					.max()
					.zip(origins.iter().map(|p| p.1).min())
					.map(|(max, min)| max - min),
				Some((side - 1) * 100)
			);
			let mut bounds = vegetation_tree_field::TreeBounds::empty();
			let mut total = 0;
			let mut selected = 0;
			let mut branches = 0;
			let mut leaves = 0;
			let mut species = BTreeMap::new();
			for (grove_kind, origin) in tiles {
				let tile = grown_tile(grove_kind, origin);
				total += tile.plant_sites().len();
				let catalog = chico::AuthoredGroveCatalog::from_tile(
					&tile,
					&chico::grove_gpu_owner_settings(),
				)
				.map_err(anyhow::Error::msg)?;
				selected += catalog.plants.len();
				branches += catalog.field.branches.len();
				leaves += catalog.field.leaves.len();
				bounds = bounds.union(catalog.field.bounds);
				for plant in catalog.plants.iter() {
					*species.entry((plant.species.label(), plant.varietal)).or_insert(0usize) += 1;
				}
			}
			assert_eq!(selected, total, "all authored plants must be represented in {kind:?}");
			if kind == PilotGrove::PatchConifer {
				// The seed-1337 conifer massives are deliberately sparse.
				assert_eq!(selected, 10);
			} else {
				assert!(selected > 20, "large fixture must have many actual selected plants");
			}
			assert!(!bounds.is_empty());
			let fixture = PatchFixture {
				kind,
				bounds,
				expected_gpu_plants: selected,
				expected_gpu_catalogs: 0,
				expected_grass_catalogs: 0,
			};
			for edge in [false, true] {
				let (camera, target) = fixture.pose(edge);
				assert!(camera.y > 0.0 && target.y > 0.0);
				assert!(camera.z < bounds.min.z, "camera must be outside the crown footprint");
				assert!(camera.distance(bounds.max) < fixture.drop_distance());
				if !edge {
					let forward = (target - camera).normalize();
					let right = forward.cross(Vec3::Y).normalize();
					let up = right.cross(forward);
					let tan_vertical = (55.0_f32.to_radians() * 0.5).tan();
					for corner in fixture.above_ground_corners() {
						let point = corner - camera;
						let depth = point.dot(forward);
						assert!(depth > 0.0);
						assert!(point.dot(up).abs() / (depth * tan_vertical) <= 1.0 / 1.08 + 1e-5);
						assert!(
							point.dot(right).abs() / (depth * tan_vertical * (16.0 / 9.0))
								<= 1.0 / 1.08 + 1e-5
						);
					}
				}
			}
			println!(
				"PATCH {kind:?} tiles={count} total={total} selected={selected} branches={branches} leaves={leaves} inventory={species:?} bounds={bounds:?} overall={:?} edge={:?} drop_m={}",
				fixture.pose(false),
				fixture.pose(true),
				fixture.drop_distance()
			);
		}
		Ok(())
	}
	use super::*;

	#[test]
	fn shadow_proof_resets_full_mode_and_key_light_for_the_next_shot() -> anyhow::Result<()> {
		let mut world = World::new();
		let sun = world.spawn((DirectionalLight::default(), crate::capture::KeySun)).id();
		let fill = world.spawn((DirectionalLight::default(), crate::capture::FillSky)).id();
		apply_shadows(&mut world, true);
		assert_eq!(
			*world.resource::<vegetation_components::CanopyShadowMode>(),
			vegetation_components::CanopyShadowMode::Full
		);
		assert!(
			world
				.get::<DirectionalLight>(sun)
				.ok_or_else(|| anyhow::anyhow!("missing key light"))?
				.shadow_maps_enabled
		);
		assert!(
			!world
				.get::<DirectionalLight>(fill)
				.ok_or_else(|| anyhow::anyhow!("missing fill light"))?
				.shadow_maps_enabled
		);
		apply_shadows(&mut world, false);
		assert_eq!(
			*world.resource::<vegetation_components::CanopyShadowMode>(),
			vegetation_components::CanopyShadowMode::Off
		);
		assert!(
			!world
				.get::<DirectionalLight>(sun)
				.ok_or_else(|| anyhow::anyhow!("missing reset key"))?
				.shadow_maps_enabled
		);
		Ok(())
	}

	#[test]
	fn gpu_capture_inventory_and_colliders_do_not_sample_palm_fronds() -> anyhow::Result<()> {
		let tile = grown_tile(ForestGroveKind::PalmShade, Vec3::ZERO);
		let plants = capture_plants(&tile, true);
		assert!(!plants.is_empty(), "the palm fixture must exercise analytic fronds");
		assert_eq!(plants.len(), tile.plant_sites().len());
		for plant in &plants {
			assert!(plant.foliage.is_empty(), "GPU capture generated sampled palm foliage");
			assert!(plant.fronds.as_ref().is_some_and(|curves| !curves.is_empty()));
			assert!(
				plant.collision_edges().next().is_some(),
				"collision source must remain available"
			);
		}
		// Camera framing uses this same analytic catalog, even for paired legacy
		// cameras; it does not ask for legacy foliage to determine its bounds.
		let catalog =
			chico::AuthoredGroveCatalog::from_tile(&tile, &chico::grove_gpu_owner_settings())
				.map_err(anyhow::Error::msg)?;
		assert!(catalog.plants.iter().all(|plant| plant.foliage.is_empty()));
		assert_eq!(
			catalog.plants.iter().map(AuthoredGrovePlant::stable_id).collect::<Vec<_>>(),
			plants.iter().map(AuthoredGrovePlant::stable_id).collect::<Vec<_>>()
		);
		Ok(())
	}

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
				&chico::grove_gpu_owner_settings(),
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
				&chico::grove_gpu_owner_settings(),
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
	fn mixed_fixture_contains_four_populated_source_groves() {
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
