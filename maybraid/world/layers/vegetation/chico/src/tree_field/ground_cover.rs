//! Match habitat to GPU growth form. Radius is in metres on level ground.
//! Height and orientation always come from the original placement.
use crate::ForestGroveTile;
use bevy::math::Vec3;
use vegetation_grass_field::{GrassPatch, GrassSpecies};
use vegetation_groves::GrovePlantSite;
use vegetation_tree_field::TreePatch;

pub(super) fn patch(tile: &ForestGroveTile, sites: Vec<GrovePlantSite>) -> GrassPatch {
	use ForestGroveTile::*;
	let seed = TreePatch::seed_from_origin(sites[0].root);
	// Overlap neighbouring cells in continuous stands. Understory plants
	// keep discrete crowns and the smaller lane budget of a single tuft.
	let (species, radius) = match tile {
		CommonTufts(_) => (GrassSpecies::flowers(), Some(2.7)),
		WildGrass(_) => (GrassSpecies::dry(), Some(1.95)),
		TallGrass(_) => (GrassSpecies::reed(), Some(1.85)),
		MonsterGrass(_) => (GrassSpecies::monster(), Some(2.25)),
		BraidGrass(_) => {
			let mut coral = GrassSpecies::flowers();
			coral.palette.tip_rgb = Vec3::new(0.88, 0.13, 0.27);
			(coral, Some(2.1))
		}
		TropicalUndergrowth(_) => (GrassSpecies::fern(), Some(1.5)),
		TropicalTufts(_) => (GrassSpecies::tropical(), Some(2.75)),
		BushScrub(_) => (GrassSpecies::dry(), None),
		_ => unreachable!("only recipes with grass sites produce ground cover"),
	};
	let patch = GrassPatch::from_oriented_height_sites(
		seed,
		sites.into_iter().map(|site| site.oriented_height()),
	)
	.with_species(species)
	.with_grove_residency();
	match radius {
		Some(radius) => patch.with_ground_cover(radius),
		None => patch.with_gpu_tufts(),
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::grove::forest_world_sample;
	use crate::{ForestGroveKind, ForestGroveRecipe, GroveGpuVisuals};
	use vegetation_grass_field::GrassForm;
	use vegetation_groves::GroveExtent;

	#[test]
	fn stands_retain_one_gpu_address_per_site_and_authored_heights() {
		use ForestGroveKind::*;
		let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(100.0, 1.0, 100.0));
		let world = forest_world_sample();
		for (kind, form) in [
			(CommonTufts, GrassForm::Flowers),
			(TropicalTufts, GrassForm::Meadow),
			(TropicalUndergrowth, GrassForm::Fern),
			(BraidGrass, GrassForm::Flowers),
			(MonsterGrass, GrassForm::Spear),
			(TallGrass, GrassForm::Reed),
			(WildGrass, GrassForm::Meadow),
		] {
			let tile = ForestGroveRecipe::uniform(kind, extent).grow(&world);
			let sites = GroveGpuVisuals::grass_sites(&tile);
			let field = patch(&tile, sites.clone());
			assert!(field.gpu_tufts && field.cover_radius_m.is_some());
			assert_eq!(field.species.form, form);
			let descriptors = field.descriptors();
			assert_eq!(descriptors.len(), sites.len());
			assert!(descriptors.iter().zip(&sites).all(|(blade, site)| {
				blade.root == site.root && (blade.height_m - site.height_m).abs() < 1e-5
			}));
			if kind == MonsterGrass {
				assert!(descriptors.iter().any(|b| b.height_m > 4.0));
			}
		}
	}
}
