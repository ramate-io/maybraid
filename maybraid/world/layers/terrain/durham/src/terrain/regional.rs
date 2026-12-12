//! Coarse immutable landform authoring. No dependency on Jersey leaves or fine terrain.

use crate::terrain::base_noise::BaseTerrainNoise;
use crate::terrain::cell::{derived_universal_scheme, CellTiling};
use crate::terrain::config::TerrainConfig;
use crate::terrain::stamps::shared::{bounds2, cell_salt, OffsetControllerGrid};
use crate::terrain::stamps::TerrainStampConfigs;
use bevy::prelude::*;
use bevy::shape::Aabb3d;
use lod::gen::{Id, OriginalId};
use lod::hcsg::{GenerationContext, GenerationScheme};
use procedural_common::SeededHash;
use std::sync::Arc;
use terrain_stamps::{
	EllipseRegion, PolylineRegion, Region2D, RegionAffineModulation, RegionNoise,
	RegionPolylineGradingModulation, StampModulation, StampSemantics, StampSet, TerrainCharacter,
	TerrainCharacterField,
};

#[derive(Debug, Clone)]
pub struct RegionalLandformLayout {
	pub grid: OffsetControllerGrid,
}

impl RegionalLandformLayout {
	pub fn from_character(character: TerrainCharacterField) -> Self {
		Self { grid: OffsetControllerGrid::new(character.size(), Vec2::ZERO) }
	}
}

impl CellTiling for RegionalLandformLayout {
	fn cell_ids(&self, region: Aabb3d) -> Vec<OriginalId> {
		self.grid.cell_ids(region)
	}
}

derived_universal_scheme!(RegionalLandformLayout, |cx| {
	let configs = cx.get_or_generate::<TerrainStampConfigs>(Id::Universal)?;
	Some(RegionalLandformLayout::from_character(configs.character))
});

/// One containing allocation, including the complete falloff of every operation.
/// The 25 km crest is authored as one spine, not independently per Jersey leaf.
/// Ranges terminate inside their allocations; cross-allocation routing is not implied.
#[derive(Debug, Clone, Component)]
pub struct RegionalLandformCell {
	pub cell: Aabb3d,
	pub stamps: StampSet,
}

impl RegionalLandformCell {
	pub fn from_config(cell: Aabb3d, character: TerrainCharacterField, height_scale: f32) -> Self {
		if !character.enabled {
			return Self { cell, stamps: StampSet::empty() };
		}
		let origin = Vec2::new(cell.min.x, cell.min.z);
		let size = character.size();
		let hash = SeededHash::new(character.seed.wrapping_add(cell_salt(cell)));
		let vertical = height_scale.max(0.0) / 500.0 * character.relief.max(0.0);
		let mut path = Vec::with_capacity(9);
		for i in 0..9 {
			let t = i as f32 / 8.0;
			let bend = (t * std::f32::consts::TAU).sin() * 0.035;
			path.push(
				origin
					+ Vec2::new(0.25 + bend + (hash.unit(i + 10) - 0.5) * 0.025, 0.17 + t * 0.66)
						* size,
			);
		}
		let range = RegionAffineModulation::new(
			Region2D::Polyline(PolylineRegion::new(path.clone(), size * 0.012)),
			1.0,
			(950.0 + hash.unit(1) * 350.0) * vertical,
			0.0,
			size * 0.12,
		)
		.with_height_noise(RegionNoise::from_seed(
			character.seed.wrapping_add(77),
			1.0 / (size * 0.075),
			250.0 * vertical,
		));
		let plain_center = character.plain_center(origin);
		let plain = RegionAffineModulation::new(
			Region2D::Ellipse(EllipseRegion {
				center: plain_center,
				radii: Vec2::new(0.18, 0.12) * size,
				rotation: 0.0,
			}),
			0.3,
			(70.0 + hash.unit(2) * 40.0) * vertical,
			0.0,
			size * 0.035,
		)
		.with_noise(RegionNoise::from_seed(
			character.seed.wrapping_add(181),
			1.0 / (size * 0.085),
			size * 0.022,
		));
		let plateau_center = character.plateau_center(origin);
		let plateau_level = (550.0 + hash.unit(3) * 180.0) * vertical;
		let plateau = RegionPolylineGradingModulation::new(
			Region2D::Ellipse(EllipseRegion {
				center: plateau_center,
				radii: Vec2::new(0.17, 0.12) * size,
				rotation: 0.0,
			}),
			vec![plateau_center - Vec2::X * size * 0.17, plateau_center + Vec2::X * size * 0.17],
			vec![plateau_level, plateau_level + 45.0 * vertical],
			0.0,
			size * 0.035,
		)
		.with_noise(RegionNoise::from_seed(
			character.seed.wrapping_add(193),
			1.0 / (size * 0.08),
			size * 0.025,
		))
		.with_height_noise(RegionNoise::from_seed(
			character.seed.wrapping_add(197),
			1.0 / (size * 0.11),
			10.0 * vertical,
		));
		let modulations = StampModulation::bind_all(
			vec![
				StampModulation::Affine(plain),
				StampModulation::PolylineGrading(plateau),
				StampModulation::Affine(range),
			],
			bounds2(cell),
		);
		Self {
			cell,
			stamps: StampSet {
				modulations,
				spine: path,
				semantics: StampSemantics::default()
					.with_tag("regional_landform")
					.with_complex_id(cell_salt(cell)),
			},
		}
	}
}

impl GenerationScheme for RegionalLandformCell {
	lod::hcsg_index_scale!(crate::terrain::index::DURHAM_INDEX_SCALE);
	fn original_ids_for(cx: &mut GenerationContext, region: Aabb3d) -> Vec<OriginalId> {
		RegionalLandformLayout::origin_ids_in(cx, region)
	}
	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		let cell = id.origin_cell_bounds()?;
		let configs = cx.get_or_generate::<TerrainStampConfigs>(Id::Universal)?;
		let base = cx.get_or_generate::<BaseTerrainNoise>(Id::Universal)?;
		Some((Self::from_config(cell, configs.character, base.height_scale), cell))
	}
}

/// A cheap regional survey shared by drainage and Jersey authoring. Gathering a
/// 40 km overview builds only a handful of regional authors, never fine cells.
#[derive(Debug, Clone)]
pub struct RegionalTerrain {
	pub base: BaseTerrainNoise,
	pub character: TerrainCharacterField,
	pub regions: Vec<Arc<RegionalLandformCell>>,
}

impl RegionalTerrain {
	pub fn gather(cx: &mut GenerationContext, bounds: Aabb3d) -> Option<Self> {
		let configs = cx.get_or_generate::<TerrainStampConfigs>(Id::Universal)?;
		let base = cx.get_or_generate::<BaseTerrainNoise>(Id::Universal)?;
		let regions = cx.get_or_generate_all_in::<RegionalLandformCell>(bounds)?;
		Some(Self { base: (*base).clone(), character: configs.character, regions })
	}

	/// Offline diagnostics use the very same author as the HCSG scheme.
	pub fn from_config(
		config: &TerrainConfig,
		stamps: &TerrainStampConfigs,
		bounds: Aabb3d,
	) -> Self {
		Self::from_base(BaseTerrainNoise::from_config(config), stamps, bounds)
	}

	pub fn from_base(base: BaseTerrainNoise, stamps: &TerrainStampConfigs, bounds: Aabb3d) -> Self {
		let layout = RegionalLandformLayout::from_character(stamps.character);
		let mut ids = layout.cell_ids(bounds);
		ids.sort();
		ids.dedup();
		let regions = ids
			.into_iter()
			.filter_map(|OriginalId(id)| id.origin_cell_bounds())
			.map(|cell| {
				Arc::new(RegionalLandformCell::from_config(
					cell,
					stamps.character,
					base.height_scale,
				))
			})
			.collect();
		Self { base: base.with_character(stamps.character), character: stamps.character, regions }
	}

	pub fn character_at(&self, x: f32, z: f32) -> TerrainCharacter {
		self.character.sample(Vec2::new(x, z))
	}

	/// Valid throughout the gathered sample domain. Operations outside it may be
	/// absent, exactly as with any other bounded HCSG snapshot.
	pub fn height_at(&self, x: f32, z: f32) -> f32 {
		self.regions.iter().fold(self.base.height_at(x, z), |height, region| {
			region.stamps.apply_elevation(height, x, z)
		})
	}
}

#[cfg(test)]
mod tests;
