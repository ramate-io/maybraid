//! Universal base terrain noise — one value for the whole world (`Id::Universal`).

use crate::terrain::cell::universal_bounds;
use crate::terrain::config::TerrainConfig;
use crate::terrain::mesh::TerrainMeshAssets;
use crate::terrain::sdf::{ComposedTerrain, TerrainSdf};
use bevy::prelude::*;
use bevy::shape::Aabb3d;
use lod::gen::{Id, OriginalId};
use lod::hcsg::{self, GenerationContext};

/// Shared heightfield noise used by every terrain cell and grading search.
#[derive(Debug, Clone, Component)]
pub struct BaseTerrainNoise {
	pub seed: u32,
	pub height_scale: f32,
	pub sdf: TerrainSdf,
}

impl BaseTerrainNoise {
	pub fn from_config(config: &TerrainConfig) -> Self {
		Self {
			seed: config.seed,
			height_scale: config.height_scale,
			sdf: TerrainSdf::new(config.seed, config.height_scale),
		}
	}

	pub fn with_character(mut self, field: terrain_stamps::TerrainCharacterField) -> Self {
		self.sdf = self.sdf.with_character(field);
		self
	}

	pub fn height_at(&self, x: f32, z: f32) -> f32 {
		self.sdf.height_at_with_all_modulations(x, z)
	}

	pub fn composed(&self) -> ComposedTerrain {
		ComposedTerrain::from_terrain(self.sdf.clone())
	}
}

impl hcsg::GenerationScheme for BaseTerrainNoise {
	lod::hcsg_index_scale!(crate::terrain::index::DURHAM_INDEX_SCALE);

	fn original_ids_for(_cx: &mut GenerationContext, _region: Aabb3d) -> Vec<OriginalId> {
		vec![OriginalId::universal()]
	}

	fn build_with_id(cx: &mut GenerationContext, id: Id) -> Option<(Self, Aabb3d)> {
		if id != Id::Universal {
			return None;
		}
		let assets = cx.get_or_generate::<TerrainMeshAssets>(Id::Universal)?;
		let configs =
			cx.get_or_generate::<crate::terrain::stamps::TerrainStampConfigs>(Id::Universal)?;
		Some((
			Self::from_config(&assets.config).with_character(configs.character),
			universal_bounds(),
		))
	}
}
