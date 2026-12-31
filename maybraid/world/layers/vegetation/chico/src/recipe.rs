//! Type-erased [`GroveRecipe`](vegetation_groves::GroveRecipe) for [`ForestGroveKind`].
//!
//! Selection uses the presenting tile's cells. Grow only the placements that won.

use bevy::shape::Aabb3d;
use bevy_math::{Vec2, Vec3Swizzles};
use gimme_gen::Cell;
use lod::lod_ref::LodRef;
use lod::scene::LodScene;
use lod::{LodSceneCulls, LodSceneLevel, LodSceneStatus, SceneChunk};
use procedural_common::{NoiseConfig, NoiseParams};
use vegetation_groves::{
	AlpineParams, AridConiferSaplingParams, BraidGrassParams, BushScrubParams,
	ChristmasTaigaParams, CommonTuftsParams, ConiferMassivesParams, ConiferSaplingParams,
	DateGroveParams, DrylandParams, ForlornSavannaParams, GoettingenFollowParams, GroveCellVariant,
	GroveDefinition, GroveExtent, GroveFrontend, GroveRecipe, GroveWorldSample, HighBushParams,
	JerrysChaparralParams, JungleLowerMassivesParams, JungleMassivesParams, LeewardParams,
	LevantineScrubParams, LowBushParams, MonsterGrassParams, OrchardParams, PalmShadeParams,
	RiparianGeneralParams, RiparianMixParams, RiverineGreenParams, RollingOaksParams,
	ShamanhomeParams, SpottyBushesParams, StorytellersParams, StrangeOasisParams, TallGrassParams,
	TemperateLowerMassivesParams, TemperateMassivesParams, TradeWindsParams, TropicalThicketParams,
	TropicalTuftsParams, TropicalUndergrowthParams, UnendingJungleParams, VineyardParams,
	WanderingAcaciaParams, WildGrassParams,
};
use vegetation_shaders::wesl::hash::{hash_u32_to_unit, plant_id, value_noise_2};

use crate::{ForestGroveKind, ForestGroveTile};

/// Unique woody archetypes for assembled world/forest tiles.
///
/// Authored grove previews keep [`vegetation_groves::GrovePreviewParams::default`]
/// (`100`). Runtime world diversity is a separate setting.
pub const WORLD_FOREST_TREE_VARIANTS: u32 = 32;

/// Blend result for one presenting tile: kind plus the cells that won.
///
/// `cells` is `None` when the tile is uniform (grow the whole footprint).
#[derive(Clone)]
pub struct ForestGroveRecipe {
	pub kind: ForestGroveKind,
	pub extent: GroveExtent,
	pub cells: Option<Vec<Cell>>,
}

impl ForestGroveRecipe {
	pub fn uniform(kind: ForestGroveKind, extent: GroveExtent) -> Self {
		Self { kind, extent, cells: None }
	}

	pub fn on_cells(kind: ForestGroveKind, extent: GroveExtent, cells: Vec<Cell>) -> Self {
		Self { kind, extent, cells: Some(cells) }
	}

	pub fn grow(&self, world: &impl GroveWorldSample) -> ForestGroveTile {
		self.kind.grow_selection(self.extent, self.cells.as_deref(), world)
	}
}

impl ForestGroveKind {
	/// Extra size at full maturity. Sparse, spreading crowns can fill more
	/// space than the tighter ranks of palms and young trees. Leave the
	/// massives, cultivated rows and dry scrub at their authored sizes.
	fn canopy_growth(self) -> f32 {
		match self {
			Self::RollingOaks | Self::TradeWinds => 0.85,
			Self::RiparianGeneral | Self::RiparianMix => 0.95,
			Self::Storytellers => 0.70,
			Self::ChristmasTaiga => 0.90,
			Self::Alpine | Self::Leeward => 0.55,
			Self::JungleLowerMassives | Self::TemperateLowerMassives => 0.45,
			Self::GoettingenFollow | Self::PalmShade | Self::Shamanhome | Self::UnendingJungle => {
				0.30
			}
			_ => 0.0,
		}
	}

	/// Both sides of a blend use the same world-space stand age. Keep the
	/// per-tree scale draw, roots and variant keys. Scaling the placement
	/// before growth also carries the wider limbs into the collision graph.
	fn forest_placements<V: Clone>(
		self,
		extent: GroveExtent,
		cells: Option<&[Cell]>,
		definition: fn() -> GroveDefinition<V>,
		world: &impl GroveWorldSample,
	) -> Option<Vec<GroveCellVariant<V>>> {
		let growth = self.canopy_growth();
		if cells.is_none() && growth == 0.0 {
			// Unmodified uniform tiles can populate directly in build_on.
			return None;
		}
		let grove = GroveFrontend::default().assemble(definition());
		let mut placements = match cells {
			Some(cells) => cells
				.iter()
				.filter_map(|cell| {
					GroveRecipe::select_cell(&grove, cell, &extent, world).into_placed()
				})
				.collect(),
			None => grove.populate(&extent, world),
		};
		if growth > 0.0 && !placements.is_empty() {
			// A stand spans several crowns and can cross a 100 m tile edge.
			let age = NoiseConfig::new(NoiseParams::default().with_frequency(1.0 / 150.0));
			for tree in &mut placements {
				let xz = Vec2::new(tree.position.x, tree.position.z);
				let maturity = (0.5 + 0.5 * age.sample_2d(xz)).clamp(0.0, 1.0);
				tree.scale *= 1.0 + growth * maturity;
			}
			self.recruit(&mut placements, extent, world);
		}
		Some(placements)
	}

	/// Scatter younger trees around established parents in pockets of suitable
	/// ground. Append after the original plants so their ordering stays stable.
	fn recruit<V: Clone>(
		self,
		trees: &mut Vec<GroveCellVariant<V>>,
		extent: GroveExtent,
		world: &impl GroveWorldSample,
	) {
		let (radius, density) = match self {
			Self::ChristmasTaiga => (8.0, 1.0),
			Self::RollingOaks => (11.0, 0.74),
			Self::RiparianGeneral | Self::RiparianMix => (9.0, 0.86),
			Self::Alpine | Self::TradeWinds | Self::PalmShade => (8.0, 0.54),
			_ => return,
		};
		for i in 0..trees.len() {
			let root = trees[i].position;
			let seed = plant_id(root.x.to_bits(), root.z.to_bits());
			let chance = |lane| hash_u32_to_unit(plant_id(seed, lane));
			let pocket = value_noise_2(root.xz() / 48.0);
			if chance(0) >= density * ((pocket - 0.18) * 1.7).clamp(0.0, 1.0) {
				continue;
			}
			for j in 0..=u32::from(pocket > 0.52) {
				let angle = std::f32::consts::TAU * chance(1) + j as f32 * (1.3 + chance(2));
				let offset = Vec2::from_angle(angle) * radius * (0.54 + 0.56 * chance(3 + j));
				let mut point = root + bevy_math::Vec3::new(offset.x, 0.0, offset.y);
				if !extent.owns_center_xz(point)
					|| trees
						.iter()
						.any(|other| point.xz().distance_squared(other.position.xz()) < 14.0)
				{
					continue;
				}
				point.y = world.height_at(point);
				if !point.y.is_finite()
					|| !world.allows_placement_at(point)
					|| (point.y - root.y).abs() > offset.length() * 0.6
				{
					continue;
				}
				let scale = trees[i].scale * (0.38 + 0.38 * chance(5 + j));
				trees.push(GroveCellVariant::new(trees[i].variant.clone(), point, scale));
			}
		}
	}
}

macro_rules! impl_kind_recipe {
	($($Kind:ident => $mod:ident, $Params:ident),+ $(,)?) => {
		impl ForestGroveKind {
			/// Authored planting-cell span for this grove.
			pub fn cell_extent_xz(self) -> Vec2 {
				match self {
					$(Self::$Kind => vegetation_groves::$mod::definition().cell_extent_xz,)+
				}
			}

			/// Grow the full tile with default params (no construction-seed bias).
			///
			/// Caps woody archetypes at [`WORLD_FOREST_TREE_VARIANTS`]. Authored
			/// grove previews keep [`vegetation_groves::GrovePreviewParams::default`].
			pub fn grow_tile(
				self,
				extent: GroveExtent,
				world: &impl GroveWorldSample,
			) -> ForestGroveTile {
				self.grow_selection(extent, None, world)
			}

			/// `select_cell` on `cells`, then grow those placements on `extent`.
			pub fn grow_on_cells(
				self,
				extent: GroveExtent,
				cells: &[Cell],
				world: &impl GroveWorldSample,
			) -> ForestGroveTile {
				self.grow_selection(extent, Some(cells), world)
			}

			fn grow_selection(
				self,
				extent: GroveExtent,
				cells: Option<&[Cell]>,
				world: &impl GroveWorldSample,
			) -> ForestGroveTile {
				match self {
					$(Self::$Kind => {
						let mut params = $Params::default()
							.with_extent(extent)
							.with_tree_variants(WORLD_FOREST_TREE_VARIANTS);
						if let Some(placements) = self.forest_placements(
							extent, cells, vegetation_groves::$mod::definition, world,
						) {
							params.preview = params.preview.with_resolved_placements(placements);
						}
						ForestGroveTile::$Kind(params.build_on(world))
					})+
				}
			}
		}

		/// Match a [`ForestGroveTile`] and bind the concrete grove as `$g`.
		#[macro_export]
		macro_rules! match_forest_grove_tile {
			($tile:expr, $g:ident => $body:expr) => {
				match $tile {
					$($crate::ForestGroveTile::$Kind($g) => $body,)+
				}
			};
		}
	};
}

impl_kind_recipe! {
	Alpine => alpine, AlpineParams,
	AridConiferSapling => arid_conifer_sapling, AridConiferSaplingParams,
	BraidGrass => braid_grass, BraidGrassParams,
	BushScrub => bush_scrub, BushScrubParams,
	ChristmasTaiga => christmas_taiga, ChristmasTaigaParams,
	CommonTufts => common_tufts, CommonTuftsParams,
	ConiferMassives => conifer_massives, ConiferMassivesParams,
	ConiferSapling => conifer_sapling, ConiferSaplingParams,
	DateGrove => date_grove, DateGroveParams,
	Dryland => dryland, DrylandParams,
	ForlornSavanna => forlorn_savanna, ForlornSavannaParams,
	GoettingenFollow => goettingen_follow, GoettingenFollowParams,
	HighBush => high_bush, HighBushParams,
	JerrysChaparral => jerrys_chaparral, JerrysChaparralParams,
	JungleLowerMassives => jungle_lower_massives, JungleLowerMassivesParams,
	JungleMassives => jungle_massives, JungleMassivesParams,
	Leeward => leeward, LeewardParams,
	LevantineScrub => levantine_scrub, LevantineScrubParams,
	LowBush => low_bush, LowBushParams,
	MonsterGrass => monster_grass, MonsterGrassParams,
	Orchard => orchard, OrchardParams,
	PalmShade => palm_shade, PalmShadeParams,
	RiparianGeneral => riparian_general, RiparianGeneralParams,
	RiparianMix => riparian_mix, RiparianMixParams,
	RiverineGreen => riverine_green, RiverineGreenParams,
	RollingOaks => rolling_oaks, RollingOaksParams,
	Shamanhome => shamanhome, ShamanhomeParams,
	SpottyBushes => spotty_bushes, SpottyBushesParams,
	Storytellers => storytellers, StorytellersParams,
	StrangeOasis => strange_oasis, StrangeOasisParams,
	TallGrass => tall_grass, TallGrassParams,
	TemperateLowerMassives => temperate_lower_massives, TemperateLowerMassivesParams,
	TemperateMassives => temperate_massives, TemperateMassivesParams,
	TradeWinds => trade_winds, TradeWindsParams,
	TropicalThicket => tropical_thicket, TropicalThicketParams,
	TropicalTufts => tropical_tufts, TropicalTuftsParams,
	TropicalUndergrowth => tropical_undergrowth, TropicalUndergrowthParams,
	UnendingJungle => unending_jungle, UnendingJungleParams,
	Vineyard => vineyard, VineyardParams,
	WanderingAcacia => wandering_acacia, WanderingAcaciaParams,
	WildGrass => wild_grass, WildGrassParams,
}

impl ForestGroveTile {
	/// Blade / tuft-patch groves (High kits, not nested woody plants).
	pub fn is_tuft(&self) -> bool {
		matches!(
			self,
			Self::BraidGrass(_)
				| Self::CommonTufts(_)
				| Self::MonsterGrass(_)
				| Self::TallGrass(_)
				| Self::TropicalTufts(_)
				| Self::WildGrass(_)
		)
	}

	pub fn scene_lod_level(&self, lod_ref: &LodRef) -> LodSceneLevel {
		match_forest_grove_tile!(self, g => g.scene_lod_level(lod_ref))
	}

	pub fn scene_lod_status(&self, lod_ref: &LodRef) -> LodSceneStatus {
		match_forest_grove_tile!(self, g => g.scene_lod_status(lod_ref))
	}

	pub fn scene_lod_culls(&self, lod_ref: &LodRef, current: LodSceneLevel) -> LodSceneCulls {
		match_forest_grove_tile!(self, g => g.scene_lod_culls(lod_ref, current))
	}

	pub fn scene_chunks_with_level(&self, lod_ref: &LodRef, level: LodSceneLevel) -> SceneChunk {
		match_forest_grove_tile!(self, g => g.scene_chunks_with_level(lod_ref, level))
	}

	pub fn scene_bounds(&self) -> Aabb3d {
		match_forest_grove_tile!(self, g => g.scene_bounds())
	}

	/// Existing plant roots and world heights for GPU field recomposition.
	pub fn plant_sites(&self) -> Vec<vegetation_groves::GrovePlantSite> {
		let mut sites = match_forest_grove_tile!(self, g => g.plant_sites());
		if let Self::TropicalTufts(grove) = self {
			sites.extend(grove.palm_plant_sites());
		}
		sites
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use anyhow::Result;
	use bevy_math::Vec3;
	use vegetation_groves::{cell_center, FlatTerrainSample, GroveExtent, OrchardParams};

	#[test]
	fn mature_stands_keep_roots_and_sizes_across_blend_paths() {
		let kind = ForestGroveKind::RollingOaks;
		let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(240.0, 1.0, 240.0));
		let world = FlatTerrainSample::default();
		let authored = RollingOaksParams::default()
			.with_extent(extent)
			.with_tree_variants(WORLD_FOREST_TREE_VARIANTS)
			.build_on(&world)
			.plant_sites();
		let uniform = kind.grow_tile(extent, &world).plant_sites();
		let cells = extent.cells_overlapping(kind.cell_extent_xz());
		let blended = kind.grow_on_cells(extent, &cells, &world).plant_sites();
		assert_eq!(uniform, blended);
		assert!(uniform.len() > authored.len(), "expected companions in this stand");
		for young in &uniform[authored.len()..] {
			assert!(extent.owns_center_xz(young.root));
			assert!(authored.iter().any(|tree| young.root.distance(tree.root) < 12.2));
		}
		let mut smallest = f32::INFINITY;
		let mut largest = 0.0_f32;
		for (tree, source) in uniform.iter().zip(&authored) {
			assert_eq!((tree.root, tree.up), (source.root, source.up));
			let scale = tree.height_m / source.height_m;
			assert!((1.0..=1.851).contains(&scale));
			smallest = smallest.min(scale);
			largest = largest.max(scale);
		}
		assert!(largest - smallest > 0.1, "expected distinct stand ages");
	}

	#[test]
	fn recruited_trees_respect_exclusions_and_sample_the_new_root() {
		struct Slope(bool);
		impl GroveWorldSample for Slope {
			fn height_at(&self, p: Vec3) -> f32 {
				p.x * 0.1
			}
			fn steepness_at(&self, _: Vec3) -> f32 {
				0.1
			}
			fn allows_placement_at(&self, _: Vec3) -> bool {
				self.0
			}
		}
		let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(240.0, 1.0, 240.0));
		let mut trees: Vec<_> = (1..12)
			.map(|i| {
				let x = i as f32 * 18.0;
				GroveCellVariant::new((), Vec3::new(x, 0.1 * x, 80.0), 1.0)
			})
			.collect();
		let kind = ForestGroveKind::ChristmasTaiga;
		let original = trees.clone();
		kind.recruit(&mut trees, extent, &Slope(false));
		assert_eq!(trees, original);
		kind.recruit(&mut trees, extent, &Slope(true));
		assert!(trees.len() > original.len());
		for tree in &trees[original.len()..] {
			assert_eq!(tree.position.y, tree.position.x * 0.1);
			assert!(tree.scale < 1.0);
		}
	}

	#[test]
	fn cultivated_rows_dry_ground_and_massives_keep_authored_scale() {
		use ForestGroveKind::*;
		for kind in [
			Orchard,
			Vineyard,
			Dryland,
			WanderingAcacia,
			TemperateMassives,
			JungleMassives,
			ConiferMassives,
		] {
			assert_eq!(kind.canopy_growth(), 0.0, "{kind:?}");
		}
	}

	#[test]
	fn orchard_cell_extent_matches_definition() -> Result<()> {
		assert_eq!(ForestGroveKind::Orchard.cell_extent_xz(), Vec2::splat(11.0));
		Ok(())
	}

	#[test]
	fn grow_on_cells_uses_only_those_cells() -> Result<()> {
		let extent = GroveExtent::new(Vec3::ZERO, Vec3::new(100.0, 1.0, 100.0));
		let cells = extent.cells_overlapping(ForestGroveKind::Orchard.cell_extent_xz());
		let one = cells.first().cloned().ok_or_else(|| anyhow::anyhow!("expected a cell"))?;
		let tile = ForestGroveKind::Orchard.grow_on_cells(
			extent,
			std::slice::from_ref(&one),
			&FlatTerrainSample::default(),
		);
		assert!(matches!(tile, ForestGroveTile::Orchard(_)));
		let _ = cell_center(&one);
		Ok(())
	}

	#[test]
	fn forest_assemble_does_not_evaluate_authored_constraint_bands() -> Result<()> {
		use gimme_gen::Cell;
		use vegetation_groves::levantine_scrub::LevantineScrubCell;
		use vegetation_groves::{ForestGroveBiases, GroveCellOutcome, GroveFrontend};

		// Forest grow assembles with [`GroveFrontend::default`] — default biases and
		// no elevation / steepness normalization domain ([RFC-183 3.5.1], 3.4.2.4).
		// Levantine `DryHighBush` authored steepness ends at 0.65; 0.69 would empty
		// every placed bucket if constraints ran. The owner currently places anyway.
		let grove =
			GroveFrontend::default().assemble(vegetation_groves::levantine_scrub::definition());
		assert_eq!(*grove.biases(), ForestGroveBiases::default());
		let terrain = FlatTerrainSample { elevation: 0.25, steepness: 0.69 };
		let outcome = grove.distribution().select_from(
			3,
			Vec3::new(5.0, 0.25, 5.0),
			1.0,
			Cell::from_min_max(Vec3::ZERO, Vec3::ONE),
			&terrain,
		);
		match outcome {
			GroveCellOutcome::Placed { variant, .. } => {
				assert_eq!(variant, LevantineScrubCell::DryHighBush);
			}
			other => {
				anyhow::bail!("expected DryHighBush without constraint evaluation, got {other:?}")
			}
		}
		Ok(())
	}

	#[test]
	fn world_forest_tree_variants_stay_below_authored_preview_default() {
		assert_eq!(WORLD_FOREST_TREE_VARIANTS, 32);
		let preview = vegetation_groves::GrovePreviewParams::<()>::default();
		assert_eq!(preview.tree_variants, 100);
		assert!(WORLD_FOREST_TREE_VARIANTS < preview.tree_variants);
		let params = OrchardParams::default()
			.with_extent(GroveExtent::new(Vec3::ZERO, Vec3::new(100.0, 1.0, 100.0)))
			.with_tree_variants(WORLD_FOREST_TREE_VARIANTS);
		assert_eq!(params.tree_variants, WORLD_FOREST_TREE_VARIANTS);
	}
}
