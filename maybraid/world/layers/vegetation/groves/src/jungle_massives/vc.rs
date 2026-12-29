mod art_direction;
use art_direction::{MassiveHonu, MassiveSope, MassiveStorybook};

use super::WOODY_LOD;
use std::sync::Arc;

use super::variants::jungle_massives_banyan::{HonuBanyanSamples, SopeBanyanSamples};

use bevy::prelude::*;
#[cfg(test)]
use bevy::shape::Aabb3d;
use clap::Args;
use lod::SceneChunk;
use lod::lod_ref::LodRef;
#[cfg(test)]
use lod::scene::LodScene;
use lod::scene::LodSceneLevel;
use material_ref::MaterialRef;
use procedural_common::{BuildWithNoise, NoiseParams};
use sbs_trees::{HonuBanyan, JungleStorybookTree, QuantizedPlant, SopesBanyan};
use vegetation_components::{Placement, VegetationComponents};

use super::{JungleMassivesCell, JungleMassivesItem, definition};
use crate::grove::vc_tuft::{patch_variant_index, variant_noise};
use crate::grove::{
	CanopyProxySite, FlatTerrainSample, FlattenedPlantList, GroveCellVariant, GroveExtent,
	GrovePreviewParams, canopy_ball_material_from_palette, canopy_proxy_site,
	frond_material_from_palette, grove_structural_footprint, nest_flattened_plant_chunk,
	placement_noise, stick_material_from_palette,
};

#[derive(Clone, Debug, Args)]
#[command(rename_all = "kebab-case")]
pub struct JungleMassivesParams {
	#[command(flatten)]
	pub preview: GrovePreviewParams<JungleMassivesCell>,
}

impl Default for JungleMassivesParams {
	fn default() -> Self {
		Self {
			preview: GrovePreviewParams::default()
				.with_terrain(FlatTerrainSample { elevation: 0.35, steepness: 0.15 }),
		}
	}
}

crate::impl_grove_preview_params!(JungleMassivesParams, JungleMassivesCell);

impl JungleMassivesParams {
	// preview accessors via impl_grove_preview_params!
	pub fn build(&self) -> JungleMassives {
		self.build_on(&self.terrain)
	}

	/// Grow placements against `world` ([`crate::GroveWorldSample::height_at`]).
	pub fn build_on(&self, world: &impl crate::GroveWorldSample) -> JungleMassives {
		JungleMassives::from_placements(
			&self.placements_on(world),
			self.grove.noise,
			&self.extent,
			self.tree_variants,
		)
	}
}

#[derive(Clone)]
enum JungleMassivesKind {
	Honu(Arc<HonuBanyan>),
	Sope(Arc<SopesBanyan>),
	JungleStorybook(Arc<JungleStorybookTree>),
}

#[derive(Clone)]
pub struct JungleMassivesPlant {
	varietal: &'static str,
	variant: u32,
	pub placement: Placement,
	kind: JungleMassivesKind,
	stick_material: MaterialRef,
	ball_material: MaterialRef,
	frond_material: MaterialRef,
}

#[derive(Clone, Component)]
pub struct JungleMassives {
	pub plants: Arc<[JungleMassivesPlant]>,
	pub structural_center: Vec3,
	pub footprint_radius: f32,
	pub extent: GroveExtent,
}

impl JungleMassives {
	/// Existing generated High geometry for the legacy comparison.
	pub fn authored_plants(&self) -> Vec<crate::grove::authored::AuthoredGrovePlant> {
		self.authored_plants_for_gpu(false)
	}

	/// Source graph and unsampled palm controls for GPU presentation.
	pub fn gpu_authored_plants(&self) -> Vec<crate::grove::authored::AuthoredGrovePlant> {
		self.authored_plants_for_gpu(true)
	}

	fn authored_plants_for_gpu(
		&self,
		gpu: bool,
	) -> Vec<crate::grove::authored::AuthoredGrovePlant> {
		use crate::grove::authored::{AuthoredGrovePlant, AuthoredSpecies};
		self.plants
			.iter()
			.map(|plant| match &plant.kind {
				JungleMassivesKind::Honu(tree) => AuthoredGrovePlant::from_vegetation(
					AuthoredSpecies::HonuBanyan,
					plant.varietal,
					plant.variant,
					Arc::clone(tree),
					plant.placement,
					&plant.stick_material,
					&plant.ball_material,
					&plant.frond_material,
					gpu,
				),
				JungleMassivesKind::Sope(tree) => AuthoredGrovePlant::from_vegetation(
					AuthoredSpecies::SopesBanyan,
					plant.varietal,
					plant.variant,
					Arc::clone(tree),
					plant.placement,
					&plant.stick_material,
					&plant.ball_material,
					&plant.frond_material,
					gpu,
				),
				JungleMassivesKind::JungleStorybook(tree) => AuthoredGrovePlant::from_vegetation(
					AuthoredSpecies::JungleStorybook,
					plant.varietal,
					plant.variant,
					Arc::clone(tree),
					plant.placement,
					&plant.stick_material,
					&plant.ball_material,
					&plant.frond_material,
					gpu,
				),
			})
			.collect()
	}

	pub fn from_placements(
		placements: &[GroveCellVariant<JungleMassivesCell>],
		grove_noise: NoiseParams,
		extent: &GroveExtent,
		tree_variants: u32,
	) -> Self {
		let plants: Arc<[JungleMassivesPlant]> = placements
			.iter()
			.map(|placed| grow_plant(placed, grove_noise, tree_variants))
			.collect::<Vec<_>>()
			.into();
		let (structural_center, footprint_radius) = grove_structural_footprint(extent);
		Self { plants, structural_center, footprint_radius, extent: *extent }
	}

	fn nest_plant_chunks(&self, lod_ref: &LodRef, level: LodSceneLevel) -> Vec<SceneChunk> {
		FlattenedPlantList::capture(&self.plants, lod_ref).nest_chunks(move |plant, plant_lod| {
			match &plant.kind {
				JungleMassivesKind::Honu(t) => nest_flattened_plant_chunk(
					Arc::clone(t),
					plant.placement,
					&plant.stick_material,
					&plant.ball_material,
					&plant.frond_material,
					plant_lod,
					level,
				),
				JungleMassivesKind::Sope(t) => nest_flattened_plant_chunk(
					Arc::clone(t),
					plant.placement,
					&plant.stick_material,
					&plant.ball_material,
					&plant.frond_material,
					plant_lod,
					level,
				),
				JungleMassivesKind::JungleStorybook(t) => nest_flattened_plant_chunk(
					Arc::clone(t),
					plant.placement,
					&plant.stick_material,
					&plant.ball_material,
					&plant.frond_material,
					plant_lod,
					level,
				),
			}
		})
	}

	fn canopy_sites(&self) -> Vec<CanopyProxySite> {
		self.plants
			.iter()
			.filter_map(|plant| {
				let material = &plant.ball_material;
				match &plant.kind {
					JungleMassivesKind::Honu(t) => canopy_proxy_site(t, plant.placement, material),
					JungleMassivesKind::Sope(t) => canopy_proxy_site(t, plant.placement, material),
					JungleMassivesKind::JungleStorybook(t) => {
						canopy_proxy_site(t, plant.placement, material)
					}
				}
			})
			.collect()
	}
}

fn grow_plant(
	placed: &GroveCellVariant<JungleMassivesCell>,
	grove_noise: NoiseParams,
	tree_variants: u32,
) -> JungleMassivesPlant {
	let variant = patch_variant_index(placed.position, tree_variants);
	let varietal = match placed.variant {
		JungleMassivesCell::MassiveJungleStorybook => "MassiveJungleStorybook",
		JungleMassivesCell::MassiveHonuBanyan => "MassiveHonuBanyan",
		JungleMassivesCell::MassiveSopesBanyan => "MassiveSopesBanyan",
	};
	let build_noise = variant_noise(grove_noise, variant);
	let palette_noise = placement_noise(grove_noise, placed.position);
	let stick_seed = palette_noise.seed;
	let canopy_seed = palette_noise.seed.wrapping_add(31);
	let stick_material =
		stick_material_from_palette(Some(placed.variant.stick_palette_mix()), stick_seed);
	let ball_material =
		canopy_ball_material_from_palette(Some(placed.variant.canopy_palette_mix()), canopy_seed);
	let frond_material =
		frond_material_from_palette(Some(placed.variant.canopy_palette_mix()), canopy_seed);

	match placed.variant.item() {
		JungleMassivesItem::Honu(banyan) => {
			let world_size =
				BuildWithNoise::<HonuBanyanSamples>::build_with_noise(banyan, build_noise)
					.geometry
					.scale
					.tree_height;
			JungleMassivesPlant {
				varietal,
				variant,
				placement: Placement::new(placed.position, 0.0)
					.with_scale(Vec3::splat((placed.scale * world_size).max(1e-4))),
				kind: JungleMassivesKind::Honu(MassiveHonu::grow_num(variant).0),
				stick_material,
				ball_material,
				frond_material,
			}
		}
		JungleMassivesItem::Sope(banyan) => {
			let world_size =
				BuildWithNoise::<SopeBanyanSamples>::build_with_noise(banyan, build_noise)
					.geometry
					.scale
					.stalk_height;
			JungleMassivesPlant {
				varietal,
				variant,
				placement: Placement::new(placed.position, 0.0)
					.with_scale(Vec3::splat((placed.scale * world_size).max(1e-4))),
				kind: JungleMassivesKind::Sope(MassiveSope::grow_num(variant).0),
				stick_material,
				ball_material,
				frond_material,
			}
		}
		JungleMassivesItem::JungleStorybook(jungle) => {
			let world_size = jungle.build_with_noise(build_noise).geometry.height();
			JungleMassivesPlant {
				varietal,
				variant,
				placement: Placement::new(placed.position, 0.0)
					.with_scale(Vec3::splat((placed.scale * world_size).max(1e-4))),
				kind: JungleMassivesKind::JungleStorybook(MassiveStorybook::grow_num(variant).0),
				stick_material,
				ball_material,
				frond_material,
			}
		}
	}
}

crate::impl_woody_grove_lod!(JungleMassives, WOODY_LOD);

#[cfg(test)]
mod tests;
