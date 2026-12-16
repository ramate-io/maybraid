//! Coarse immutable landform authoring. No dependency on Jersey leaves or fine terrain.

mod bluff;

use crate::terrain::base_noise::BaseTerrainNoise;
use crate::terrain::cell::{derived_universal_scheme, CellTiling};
use crate::terrain::config::TerrainConfig;
use crate::terrain::regional::bluff::BluffProfile;
use crate::terrain::stamps::shared::{bounds2, cell_salt, OffsetControllerGrid};
use crate::terrain::stamps::TerrainStampConfigs;
use bevy::prelude::*;
use bevy::shape::Aabb3d;
use lod::gen::{Id, OriginalId};
use lod::hcsg::{GenerationContext, GenerationScheme};
use procedural_common::SeededHash;
use std::sync::Arc;
use terrain_stamps::{
	LandformCrest, LandformEnvelopeModulation, LandformLobe, RegionNoise, StampModulation,
	StampSemantics, StampSet, TerrainCharacter, TerrainCharacterField,
};

#[derive(Debug, Clone)]
pub struct RegionalLandformLayout {
	pub grid: OffsetControllerGrid,
	systems: OffsetControllerGrid,
}

impl RegionalLandformLayout {
	pub fn from_character(character: TerrainCharacterField) -> Self {
		Self {
			grid: OffsetControllerGrid::new(character.size(), Vec2::ZERO),
			// Offset the parent grid so a chain can cross the origin as well.
			systems: OffsetControllerGrid::new(
				character.size() * 4.0,
				Vec2::splat(-1.5 * character.size()),
			),
		}
	}
}

impl CellTiling for RegionalLandformLayout {
	fn cell_ids(&self, region: Aabb3d) -> Vec<OriginalId> {
		self.systems
			.cell_ids(region)
			.into_iter()
			.chain(self.grid.cell_ids(region))
			.collect()
	}
}

derived_universal_scheme!(RegionalLandformLayout, |cx| {
	let configs = cx.get_or_generate::<TerrainStampConfigs>(Id::Universal)?;
	Some(RegionalLandformLayout::from_character(configs.character))
});

/// A system or subsidiary region. Each owns complete, bounded stamps, so
/// children never need to fetch their neighbours to finish a mountain chain.
#[derive(Debug, Clone, Component)]
pub struct RegionalLandformCell {
	pub cell: Aabb3d,
	pub stamps: StampSet,
}

impl RegionalLandformCell {
	const STRAND_PROBABILITIES: [f32; 3] = [1.0, 0.54, 0.24];
	const STRAND_SALT: u32 = 300;
	const PATH_SALT: u32 = 401;
	const MAX_STRIKE_SPREAD_RAD: f32 = 1.45;
	const HALF_LENGTH_MIN: f32 = 0.15;
	const HALF_LENGTH_SPREAD: f32 = 0.17;
	const WIDTH_MIN: f32 = 0.065;
	const WIDTH_SPREAD: f32 = 0.082;
	const PATH_SEGMENTS: u32 = 8;
	const BEND_AMPLITUDE: f32 = 0.032;
	const BEND_JITTER: f32 = 0.024;

	pub fn from_config(cell: Aabb3d, character: TerrainCharacterField, height_scale: f32) -> Self {
		if !character.enabled {
			return Self { cell, stamps: StampSet::empty() };
		}
		let origin = Vec2::new(cell.min.x, cell.min.z);
		let size = cell.max.x - cell.min.x;
		let system = size > character.size() * 2.0;
		let center = origin + Vec2::splat(size * 0.5);
		let (uplift, strike) = character.province(center);
		let hash = SeededHash::new(
			character.seed.wrapping_add(cell_salt(cell)).wrapping_add(size.to_bits()),
		);
		let vertical = height_scale.max(0.0) / 500.0 * character.relief.max(0.0);
		let mut forms = Vec::new();
		let mut spine = Vec::new();
		if !system {
			let (plain, cap) = character.lowlands(origin);
			if plain {
				forms.push(Self::plain(character.plain_center(origin), size, &hash, vertical));
			}
			if cap {
				forms.push(Self::plateau(character.plateau_center(origin), size, &hash, vertical));
			}
		}
		// Each strand has its own bearing, length, bends and passes. Entire
		// lowland regions may have no ridges, including no parent chain.
		let affinity = ((uplift - 0.18) * 1.6).clamp(0.0, 1.0);
		let occupancy = if system { 0.14 + affinity * 0.68 } else { 0.12 + affinity * 0.84 };
		for (strand, probability) in Self::STRAND_PROBABILITIES.into_iter().enumerate() {
			let strand = strand as u32;
			if hash.unit(Self::STRAND_SALT + strand) >= occupancy * probability {
				continue;
			}
			let draw = SeededHash::new(hash.seed.wrapping_add(Self::PATH_SALT + strand));
			let axis =
				strike.rotate(Vec2::from_angle((draw.unit(4) - 0.5) * Self::MAX_STRIKE_SPREAD_RAD));
			let across = Vec2::new(-axis.y, axis.x);
			let half_length = Self::HALF_LENGTH_MIN + draw.unit(5) * Self::HALF_LENGTH_SPREAD;
			let width =
				(Self::WIDTH_MIN + draw.unit(6) * Self::WIDTH_SPREAD).min(0.47 - half_length);
			// Bound every lobe, including the lateral excursion of the spine.
			let room = Vec2::splat(0.49 - width) - axis.abs() * half_length - across.abs() * 0.045;
			let offset = (Vec2::new(draw.unit(7), draw.unit(8)) * 2.0 - Vec2::ONE) * room;
			let phase = draw.unit(9) * std::f32::consts::TAU;
			let path: Vec<_> = (0..=Self::PATH_SEGMENTS)
				.map(|i| {
					let t = i as f32 / Self::PATH_SEGMENTS as f32;
					let bend = (phase + t * std::f32::consts::TAU).sin() * Self::BEND_AMPLITUDE
						+ (draw.unit(i + 10) - 0.5) * Self::BEND_JITTER;
					center
						+ size * (offset + axis * ((2.0 * t - 1.0) * half_length) + across * bend)
				})
				.collect();
			let level = if system { 450.0 + 750.0 * affinity } else { 380.0 + 550.0 * affinity };
			let level = level * (0.8 + draw.unit(1) * 0.45) * vertical;
			// High-uplift provinces concentrate their relief in a few dominant
			// divides. Low saddles remain along the same watershed.
			let prominence = affinity * affinity * draw.unit(155);
			let range = Self::range(
				&path,
				size,
				width,
				&draw,
				level * (0.85 + prominence),
				vertical * (0.75 + 1.75 * prominence),
			);
			if spine.is_empty() {
				spine = path;
			}
			forms.push(range);
		}
		let modulations = StampModulation::bind_all(
			forms.into_iter().map(StampModulation::LandformEnvelope).collect(),
			bounds2(cell),
		);
		Self {
			cell,
			stamps: StampSet {
				modulations,
				spine,
				semantics: StampSemantics::default()
					.with_tag("regional_landform")
					.with_complex_id(hash.seed),
			},
		}
	}

	fn range(
		path: &[Vec2],
		size: f32,
		width: f32,
		hash: &SeededHash,
		range_level: f32,
		vertical: f32,
	) -> LandformEnvelopeModulation {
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
					radii: Vec2::new(1.0, 0.78 + hash.unit(i as u32 + 40) * 0.22) * size * width,
					core: 0.0,
					level: range_level * (0.66 + hash.unit(i as u32 + 60) * 0.42),
					tilt: Vec2::ZERO,
				}
			})
			.collect();
		let crest_levels = (0..path.len())
			.map(|i| {
				let level = match i {
					_ if i == 0 || i + 1 == path.len() => 0.0,
					_ if hash.unit(i as u32 + 130) < 0.32 => 75.0,
					_ => 260.0 + 80.0 * hash.unit(i as u32 + 140),
				};
				level * vertical
			})
			.collect();
		LandformEnvelopeModulation {
			lobes: range_lobes,
			retained_relief: 0.68,
			contour: None,
			bluff: Some(BluffProfile::RANGE.build(hash.seed, size)),
			crest: Some(LandformCrest {
				path: path.to_vec(),
				levels: crest_levels,
				half_width: size * (0.017 + hash.unit(150) * 0.006),
			}),
		}
	}

	fn plain(
		plain_center: Vec2,
		size: f32,
		hash: &SeededHash,
		vertical: f32,
	) -> LandformEnvelopeModulation {
		let plain_level = (70.0 + hash.unit(2) * 40.0) * vertical;
		LandformEnvelopeModulation {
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
			contour: None,
			bluff: None,
			crest: None,
		}
	}

	fn plateau(
		center: Vec2,
		size: f32,
		hash: &SeededHash,
		vertical: f32,
	) -> LandformEnvelopeModulation {
		const LEVEL_MIN_M: f32 = 550.0;
		const LEVEL_SPREAD_M: f32 = 180.0;
		const TILT_DELTA_M: Vec2 = Vec2::new(45.0, -18.0);
		const TILT_SPAN: f32 = 0.34;
		const POSITION_SPREAD: f32 = 0.018;
		const LOBE_LEVEL_SPREAD_M: f32 = 22.0;
		const CAP_RELIEF: f32 = 0.12;
		const CONTOUR_SCALE: f32 = 0.068;
		const CONTOUR_WARP: f32 = 0.45;
		const ORIENTATION_SALT: u32 = 121;
		const CONTOUR_SALT: u32 = 122;
		let axis = Vec2::from_angle(hash.unit(ORIENTATION_SALT) * std::f32::consts::TAU);
		// Relative offsets, radii and flat core fractions describe a single tilted cap.
		const SHOULDERS: [(Vec2, Vec2, f32); 3] = [
			(Vec2::new(-0.065, 0.005), Vec2::new(0.125, 0.115), 0.28),
			(Vec2::new(0.065, 0.025), Vec2::new(0.12, 0.095), 0.32),
			(Vec2::new(0.015, -0.055), Vec2::new(0.105, 0.10), 0.5),
		];
		let level = (LEVEL_MIN_M + hash.unit(3) * LEVEL_SPREAD_M) * vertical;
		let tilt = axis.rotate(TILT_DELTA_M) * vertical / (size * TILT_SPAN);
		let lobes = SHOULDERS
			.into_iter()
			.enumerate()
			.map(|(i, (offset, radii, core))| {
				let jitter = |salt| hash.unit(i as u32 + salt) - 0.5;
				let offset = axis
					.rotate(offset + Vec2::new(jitter(90), jitter(100)) * POSITION_SPREAD)
					* size;
				let local_level =
					level + tilt.dot(offset) + jitter(110) * LOBE_LEVEL_SPREAD_M * vertical;
				LandformLobe {
					center: center + offset,
					radii: radii * size,
					core,
					level: local_level,
					tilt,
					axis,
				}
			})
			.collect();
		LandformEnvelopeModulation {
			lobes,
			retained_relief: CAP_RELIEF,
			crest: None,
			contour: Some(Arc::new(RegionNoise::from_seed(
				hash.seed.wrapping_add(CONTOUR_SALT),
				(size * CONTOUR_SCALE).recip(),
				CONTOUR_WARP,
			))),
			bluff: Some(BluffProfile::PLATEAU.build(hash.seed, size)),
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
	/// Parent envelopes establish the datum that the smaller shoulders refine.
	pub(super) fn ordered_regions(
		mut cells: Vec<Arc<RegionalLandformCell>>,
	) -> Vec<Arc<RegionalLandformCell>> {
		cells.sort_by(|a, b| {
			(b.cell.max.x - b.cell.min.x)
				.total_cmp(&(a.cell.max.x - a.cell.min.x))
				.then(a.cell.min.x.total_cmp(&b.cell.min.x))
				.then(a.cell.min.z.total_cmp(&b.cell.min.z))
		});
		cells
	}
	pub fn gather(cx: &mut GenerationContext, bounds: Aabb3d) -> Option<Self> {
		let configs = cx.get_or_generate::<TerrainStampConfigs>(Id::Universal)?;
		let base = cx.get_or_generate::<BaseTerrainNoise>(Id::Universal)?;
		let regions =
			Self::ordered_regions(cx.get_or_generate_all_in::<RegionalLandformCell>(bounds)?);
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
		Self {
			base: base.with_character(stamps.character),
			character: stamps.character,
			regions: Self::ordered_regions(regions),
		}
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
