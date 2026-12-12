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
	LandformCrest, LandformEnvelopeModulation, LandformLobe, StampModulation, StampSemantics,
	StampSet, TerrainCharacter, TerrainCharacterField,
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
		// Several overlapping shoulders author one silhouette. Normalize their
		// targets so overlap cannot stack a full range lift repeatedly.
		let range_level = (1000.0 + hash.unit(1) * 250.0) * vertical;
		let range_lobes = path
			.iter()
			.enumerate()
			.map(|(i, &center)| {
				let tangent =
					if i + 1 < path.len() { path[i + 1] - center } else { center - path[i - 1] };
				let axis = tangent.normalize_or_zero();
				LandformLobe {
					center,
					axis,
					radii: Vec2::new(0.15, 0.13 + hash.unit(i as u32 + 40) * 0.025) * size,
					core: 0.0,
					level: range_level * (0.66 + hash.unit(i as u32 + 60) * 0.42),
					tilt: Vec2::ZERO,
				}
			})
			.collect();
		let crest_levels = (0..path.len())
			.map(|i| {
				let level = match i {
					0 | 8 => 0.0,
					3 | 6 => 75.0,
					_ => 260.0 + 80.0 * hash.unit(i as u32 + 140),
				};
				level * vertical
			})
			.collect();
		let range = LandformEnvelopeModulation {
			lobes: range_lobes,
			retained_relief: 0.85,
			crest: Some(LandformCrest {
				path: path.clone(),
				levels: crest_levels,
				half_width: size * (0.017 + hash.unit(150) * 0.006),
			}),
		};
		let plain_center = character.plain_center(origin);
		let plain_level = (70.0 + hash.unit(2) * 40.0) * vertical;
		let plain = LandformEnvelopeModulation {
			lobes: vec![
				Self::lobe(
					plain_center + Vec2::new(-0.06, 0.01) * size,
					Vec2::new(0.15, 0.13) * size,
					0.25,
					plain_level,
					Vec2::ZERO,
				),
				Self::lobe(
					plain_center + Vec2::new(0.07, -0.02) * size,
					Vec2::new(0.13, 0.105) * size,
					0.3,
					plain_level + 15.0 * vertical,
					Vec2::ZERO,
				),
			],
			retained_relief: 0.3,
			crest: None,
		};
		let plateau_center = character.plateau_center(origin);
		let plateau_level = (550.0 + hash.unit(3) * 180.0) * vertical;
		let tilt = Vec2::new(45.0, -18.0) * vertical / (size * 0.34);
		let plateau_lobes = [
			(Vec2::new(-0.065, 0.005), Vec2::new(0.125, 0.115), 0.28),
			(Vec2::new(0.065, 0.025), Vec2::new(0.12, 0.095), 0.32),
			(Vec2::new(0.015, -0.055), Vec2::new(0.105, 0.10), 0.5),
		]
		.into_iter()
		.enumerate()
		.map(|(i, (offset, radii, core))| {
			let offset = (offset
				+ Vec2::new(hash.unit(i as u32 + 90) - 0.5, hash.unit(i as u32 + 100) - 0.5)
					* 0.018) * size;
			Self::lobe(
				plateau_center + offset,
				radii * size,
				core,
				plateau_level
					+ tilt.dot(offset)
					+ (hash.unit(i as u32 + 110) - 0.5) * 22.0 * vertical,
				tilt,
			)
		})
		.collect();
		let plateau =
			LandformEnvelopeModulation { lobes: plateau_lobes, retained_relief: 0.12, crest: None };
		let modulations = StampModulation::bind_all(
			vec![
				StampModulation::LandformEnvelope(plain),
				StampModulation::LandformEnvelope(plateau),
				StampModulation::LandformEnvelope(range),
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
	fn lobe(center: Vec2, radii: Vec2, core: f32, level: f32, tilt: Vec2) -> LandformLobe {
		LandformLobe { center, radii, axis: Vec2::X, core, level, tilt }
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
