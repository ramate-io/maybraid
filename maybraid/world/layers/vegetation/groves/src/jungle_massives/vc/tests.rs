use super::*;
use anyhow::Result;

fn small_grove() -> JungleMassives {
	JungleMassivesParams::default()
		.with_extent(GroveExtent::new(Vec3::ZERO, Vec3::new(250.0, 1.0, 250.0)))
		.build()
}

fn plant_height(plant: &JungleMassivesPlant) -> f32 {
	match &plant.kind {
		JungleMassivesKind::Honu(t) => t.geometry.scale.tree_height,
		JungleMassivesKind::Sope(t) => t.geometry.scale.stalk_height,
		JungleMassivesKind::JungleStorybook(t) => t.geometry.height(),
	}
}

fn plant_seed(plant: &JungleMassivesPlant) -> i32 {
	match &plant.kind {
		JungleMassivesKind::Honu(t) => t.geometry.canopy_noise.seed,
		JungleMassivesKind::Sope(t) => t.geometry.canopy_noise.seed,
		JungleMassivesKind::JungleStorybook(t) => t.geometry.canopy_noise.seed,
	}
}

#[test]
fn high_medium_nest_one_flattened_host_per_tree() -> Result<()> {
	let grove = small_grove();
	crate::grove::woody_checks::assert_high_medium_nests_plants(
		&grove,
		grove.plants.len(),
		"jungle-massives plants",
	)?;

	let camera = Transform::from_translation(Vec3::new(40.0, 2.0, 40.0));
	let bounds = Aabb3d::from_min_max(Vec3::ZERO, Vec3::ONE);
	let lod_ref = LodRef {
		entity: Entity::PLACEHOLDER,
		previous_transform: &camera,
		current_transform: &camera,
		bounds: &bounds,
	};

	assert_eq!(grove.stick_nodes_for_level(LodSceneLevel::Low).len(), 0);
	let low_foliage = grove.foliage_nodes_for_level(LodSceneLevel::Low).len();
	assert_eq!(low_foliage, grove.plants.len());
	assert!(grove.foliage_nodes_for_level(LodSceneLevel::UltraLow).len() <= low_foliage);
	let lod::SceneChunk::Primitive { weight, .. } =
		grove.scene_chunks_with_level(&lod_ref, LodSceneLevel::Low)
	else {
		anyhow::bail!("Low jungle-massives should emit one flattened canopy collection");
	};
	assert_eq!(weight, vegetation_components::FLATTENED_KIT_CHUNK_WEIGHT);
	Ok(())
}

#[test]
fn tree_variants_quantize_archetypes() -> Result<()> {
	let mut params = JungleMassivesParams::default()
		.with_extent(GroveExtent::new(Vec3::ZERO, Vec3::new(250.0, 1.0, 250.0)));
	params.tree_variants = 4;
	let grove = params.build();
	crate::grove::woody_checks::assert_quantized_archetypes(
		&grove.plants,
		4,
		"jungle-massives plants",
		plant_height,
		plant_seed,
	)?;
	Ok(())
}

#[test]
fn painterly_profiles_preserve_massive_height_samples() -> Result<()> {
	let noise = NoiseParams { seed: 173, ..NoiseParams::default() };
	for cell in [
		JungleMassivesCell::MassiveHonuBanyan,
		JungleMassivesCell::MassiveSopesBanyan,
		JungleMassivesCell::MassiveJungleStorybook,
	] {
		let placed = GroveCellVariant::new(cell, Vec3::new(1640.7383, 12.0, 1852.2115), 1.13);
		let variant = patch_variant_index(placed.position, 100);
		let build_noise = variant_noise(noise, variant);
		let original_height = match cell.item() {
			JungleMassivesItem::Honu(p) => {
				BuildWithNoise::<HonuBanyanSamples>::build_with_noise(p, build_noise)
					.geometry
					.scale
					.tree_height
			}
			JungleMassivesItem::Sope(p) => {
				BuildWithNoise::<SopeBanyanSamples>::build_with_noise(p, build_noise)
					.geometry
					.scale
					.stalk_height
			}
			JungleMassivesItem::JungleStorybook(p) => {
				p.build_with_noise(build_noise).geometry.height()
			}
		};
		let plant = grow_plant(&placed, noise, 100);
		assert_eq!(plant.placement.translation, placed.position);
		assert_eq!(plant.placement.scale, Vec3::splat(placed.scale * original_height));
		assert!((plant_height(&plant) - 1.0).abs() < 1e-6);
		assert!(original_height >= 60.0, "massive height must retain authored meter scale");
	}
	Ok(())
}
