//! One ground-cover program per presenting tile and layer. The GPU resolves
//! grass votes. Mixed groves keep their original woody bucket weights and poses.

use bevy_math::Vec2;
use vegetation_grass_field::{GrassHabitat, GrassPatch};
use vegetation_groves::{
	bush_scrub::{self, BushScrubItem},
	tropical_tufts::{self, TropicalTuftsItem},
	tropical_undergrowth::{self, TropicalUndergrowthItem},
	BushScrubParams, GroveCellVariant, GroveDefinition, GroveExtent, GroveFrontend,
	GroveWorldSample, TropicalTuftsParams, TropicalUndergrowthParams,
};

use crate::assemble::recipes_from_slots;
use crate::blend::BlendSlot;
use crate::{
	ChicoGrove, ForestGroveKind, ForestGroveRecipe, ForestGroveTile, ForestLayer,
	WORLD_FOREST_TREE_VARIANTS,
};

#[derive(Clone)]
pub(crate) struct GrassSelection {
	/// Producer of each 100 m grove, X fastest, increasing Z. Empty layers vote bare.
	kinds: [Option<ForestGroveKind>; 9],
	seed: u32,
	pub(crate) climate: [bevy_math::Vec4; 4],
	pub(crate) legacy_slots: Vec<BlendSlot>,
}

impl ForestGroveKind {
	pub(crate) fn grass_habitat(self) -> GrassHabitat {
		match self {
			Self::CommonTufts => GrassHabitat::Meadow,
			Self::WildGrass => GrassHabitat::Dry,
			Self::TallGrass => GrassHabitat::Tall,
			Self::MonsterGrass => GrassHabitat::Monster,
			Self::BraidGrass => GrassHabitat::Coral,
			Self::TropicalUndergrowth => GrassHabitat::Fern,
			Self::TropicalTufts => GrassHabitat::Tropical,
			Self::BushScrub => GrassHabitat::Scrub,
			_ => GrassHabitat::Bare,
		}
	}

	pub(crate) fn has_grass(self) -> bool {
		self.grass_habitat() != GrassHabitat::Bare
	}

	fn has_wood(self) -> bool {
		!matches!(
			self,
			Self::CommonTufts
				| Self::WildGrass
				| Self::TallGrass
				| Self::MonsterGrass
				| Self::BraidGrass
		)
	}
}

impl ChicoGrove {
	pub(crate) fn streamed(
		extent: GroveExtent,
		layer: ForestLayer,
		kinds: [Option<ForestGroveKind>; 9],
		seed: u32,
		legacy_slots: Vec<BlendSlot>,
	) -> Self {
		let mut recipes = recipes_from_slots(extent, &legacy_slots, ForestGroveKind::has_wood);
		let grass = if kinds.iter().flatten().any(|kind| kind.has_grass())
			|| BlendSlot::planted_kinds(&legacy_slots).any(ForestGroveKind::has_grass)
		{
			// Metadata readers need the kinds, never per-site CPU winners. A
			// diagonal mixed source contributes only grass, never remote wood.
			for kind in kinds[4].into_iter().chain(kinds.into_iter().flatten()) {
				if kind.has_grass() && !recipes.iter().any(|r| r.kind == kind) {
					recipes.push(ForestGroveRecipe::on_cells(kind, extent, Vec::new()));
				}
			}
			Some(GrassSelection {
				climate: [bevy_math::Vec4::ZERO; 4],
				kinds,
				seed: seed ^ (layer.id_y() as u32).wrapping_mul(0x9e3779b9),
				legacy_slots,
			})
		} else {
			None
		};
		Self { extent, layer, recipes, grass }
	}

	pub(crate) fn grow_wood(&self, world: &impl GroveWorldSample) -> Vec<ForestGroveTile> {
		self.recipes
			.iter()
			.filter(|r| r.kind.has_wood() && !r.cells.as_ref().is_some_and(Vec::is_empty))
			.map(|r| r.grow_wood(world))
			.collect()
	}
}

impl GrassSelection {
	pub(crate) fn patch(
		&self,
		extent: GroveExtent,
		column: impl FnMut(Vec2) -> Option<(f32, bool)>,
	) -> Option<GrassPatch> {
		let habitats = self
			.kinds
			.map(|kind| kind.map_or(GrassHabitat::Bare, ForestGroveKind::grass_habitat));
		if habitats.iter().all(|&habitat| habitat == GrassHabitat::Bare) {
			return None;
		}
		let min = extent.min();
		let patch = GrassPatch::population_with_water(
			Vec2::new(min.x, min.z),
			extent.max().x - min.x,
			self.seed,
			habitats,
			column,
		);
		(!patch.is_empty()).then(|| patch.with_ground_weights(self.climate))
	}
}

impl ForestGroveRecipe {
	/// Keep every bucket in its original position and with its original weight.
	/// Grass wins become empty outcomes before placement or kit construction.
	fn woody_placements<V: Copy>(
		&self,
		mut definition: GroveDefinition<V>,
		is_wood: impl Fn(V) -> bool,
		world: &impl GroveWorldSample,
	) -> Vec<GroveCellVariant<V>> {
		for bucket in &mut definition.distribution.buckets {
			bucket.item = bucket.item.filter(|&item| is_wood(item));
		}
		let grove = GroveFrontend::default().assemble(definition);
		match &self.cells {
			None => grove.populate(&self.extent, world),
			Some(cells) => cells
				.iter()
				.filter_map(|cell| grove.select_cell(cell, &self.extent, world).into_placed())
				.collect(),
		}
	}

	fn grow_wood(&self, world: &impl GroveWorldSample) -> ForestGroveTile {
		macro_rules! mixed {
			($kind:ident, $params:ident, $module:ident, $is_wood:expr) => {{
				let mut params = $params::default()
					.with_extent(self.extent)
					.with_tree_variants(WORLD_FOREST_TREE_VARIANTS);
				let wood = self.woody_placements($module::definition(), $is_wood, world);
				params.preview = params.preview.with_resolved_placements(wood);
				ForestGroveTile::$kind(params.build_on(world))
			}};
		}
		match self.kind {
			ForestGroveKind::BushScrub => {
				mixed!(BushScrub, BushScrubParams, bush_scrub, |v| matches!(
					v.item(),
					BushScrubItem::Bush(_)
				))
			}
			ForestGroveKind::TropicalTufts => {
				mixed!(TropicalTufts, TropicalTuftsParams, tropical_tufts, |v| matches!(
					v.item(),
					TropicalTuftsItem::PalmBush(_)
				))
			}
			ForestGroveKind::TropicalUndergrowth => mixed!(
				TropicalUndergrowth,
				TropicalUndergrowthParams,
				tropical_undergrowth,
				|v| !matches!(
					v.item(),
					TropicalUndergrowthItem::Tuft(_) | TropicalUndergrowthItem::Patch(_)
				)
			),
			_ => self.grow(world),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{grove::forest_world_sample, GroveGpuVisuals};
	use bevy_math::Vec3;

	fn uniform(kind: ForestGroveKind, layer: ForestLayer) -> ChicoGrove {
		let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(100.0, 1.0, 100.0));
		let slot = BlendSlot { center: crate::blend::tile_center_xz(extent), kind: Some(kind) };
		ChicoGrove::streamed(extent, layer, [Some(kind); 9], 42, vec![slot])
	}

	#[test]
	fn grass_only_sources_have_no_cpu_winners_or_sites() -> anyhow::Result<()> {
		use ForestGroveKind::*;
		for kind in [CommonTufts, WildGrass, TallGrass, MonsterGrass, BraidGrass] {
			let grove = uniform(kind, ForestLayer::Tufts);
			assert_eq!(grove.recipes.len(), 1);
			assert!(grove.recipes[0].cells.as_ref().is_some_and(Vec::is_empty));
			assert!(grove.grow_wood(&forest_world_sample()).is_empty());
			let grass = grove.grass.as_ref().ok_or_else(|| anyhow::anyhow!("missing {kind:?}"))?;
			let mut calls = 0;
			let patch = grass
				.patch(grove.extent, |p| {
					calls += 1;
					Some((p.x + p.y, false))
				})
				.ok_or_else(|| anyhow::anyhow!("missing population"))?;
			assert_eq!(calls, 33 * 33);
			assert!(patch.grove_residency && patch.population.is_some());
			assert!(patch.samples.is_empty() && patch.gpu_reservation.is_none());
			assert!(patch.slot_count() > 0);
			let bounds = patch.bounds(&Default::default());
			assert!(bounds.min.y <= 0.0 && bounds.max.y >= 200.0);
			assert!(grass.patch(grove.extent, |_| None).is_none());
		}
		Ok(())
	}

	#[test]
	fn mixed_sources_keep_woody_poses_and_fallback_restores_grass() {
		use ForestGroveKind::*;
		let world = forest_world_sample();
		for kind in [TropicalTufts, BushScrub, TropicalUndergrowth] {
			let grove = uniform(kind, kind.gpu_layer());
			let legacy = grove.grow(&world);
			let wood = grove.grow_wood(&world);
			assert_eq!(legacy.len(), 1);
			assert_eq!(wood.len(), 1);
			let grass = GroveGpuVisuals::grass_sites(&legacy[0]);
			assert!(GroveGpuVisuals::grass_sites(&wood[0]).is_empty());
			let mut expected = legacy[0].plant_sites();
			expected.retain(|site| !grass.iter().any(|tuft| tuft.root == site.root));
			assert_eq!(wood[0].plant_sites(), expected, "{kind:?}");
		}
	}

	#[test]
	fn unsupported_backend_cannot_admit_a_population() {
		let _lock = GroveGpuVisuals::lock_admission();
		GroveGpuVisuals::admit(true);
		assert!(!GroveGpuVisuals::population_admitted());
		let grove = uniform(ForestGroveKind::CommonTufts, ForestLayer::Tufts);
		assert!(
			crate::ChicoGroveHost::for_population(&[], &grove, None, Default::default()).is_none()
		);
		let fallback = grove.grow(&forest_world_sample());
		let hosts = crate::ChicoGroveHost::legacy_tiles(&fallback, grove.layer);
		assert_eq!(hosts.len(), 1);
		assert!(!hosts[0].gpu_visuals().replaces_kits());
		assert!(!hosts[0].tile.plant_sites().is_empty());
		GroveGpuVisuals::admit(false);
	}
}
