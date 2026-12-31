//! A residency input describes terrain and habitat, never individual plants.
//! Coordinates in the 3×3 stencil and the elevation grid run +X, then +Z.
use crate::{GrassBounds, GrassFieldSettings, GrassPatch, GrassSpecies};
use bevy::math::{Vec2, Vec3, Vec4};
use std::sync::Arc;

/// Three independent stratified lattices. See populate.wesl.
pub(crate) const SLOTS: usize = 40 * 40 + 24 * 24 + 16 * 8;
const GRID: usize = 33;
const WATER_WORDS: usize = (GRID * GRID).div_ceil(32);
pub(crate) const TILE_BYTES: usize = (20 + WATER_WORDS + GRID * GRID) * 4;
const HOLE: f32 = -1.0e20;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u32)]
pub enum GrassHabitat {
	#[default]
	Bare,
	Meadow,
	Dry,
	Tall,
	Monster,
	Coral,
	Fern,
	Tropical,
	Scrub,
}

#[derive(Clone, Debug)]
pub struct Population {
	origin: Vec2,
	side_m: f32,
	seed: u32,
	habitats: [GrassHabitat; 9],
	// Four corner samples, packed as unorm8 arid, meadow, jungle, woodland.
	climate: [u32; 4],
	wet: [u32; WATER_WORDS],
	heights: Arc<[f32]>,
	y_range: Vec2,
	debug: bool,
	pub(crate) coverage: f32,
}

impl GrassPatch {
	/// The same seed must be shared by adjacent tiles of a layer. Terrain is
	/// sampled at *inclusive* endpoints so both owners agree at their border.
	pub fn population(
		origin: Vec2,
		side_m: f32,
		seed: u32,
		habitats: [GrassHabitat; 9],
		mut height: impl FnMut(Vec2) -> Option<f32>,
	) -> Self {
		Self::population_with_water(origin, side_m, seed, habitats, |p| {
			height(p).map(|h| (h, false))
		})
	}

	/// Attach one bit of water coverage per terrain vertex, independent of
	/// grass density. None denotes missing ground, never an artificial shore.
	pub fn population_with_water(
		origin: Vec2,
		side_m: f32,
		seed: u32,
		habitats: [GrassHabitat; 9],
		mut column: impl FnMut(Vec2) -> Option<(f32, bool)>,
	) -> Self {
		let mut wet = [0u32; WATER_WORDS];
		assert!(side_m.is_finite() && side_m > 0.0 && origin.is_finite());
		let mut y_range = Vec2::new(f32::MAX, f32::MIN);
		let heights = (0..GRID * GRID)
			.map(|i| {
				let uv = Vec2::new((i % GRID) as f32, (i / GRID) as f32) / (GRID - 1) as f32;
				let Some((y, water)) = column(origin + uv * side_m).filter(|(v, _)| v.is_finite())
				else {
					return HOLE;
				};
				if water {
					wet[i / 32] |= 1 << (i % 32);
				}
				y_range.x = y_range.x.min(y);
				y_range.y = y_range.y.max(y);
				y
			})
			.collect();
		let mut patch = Self::new(seed, GrassSpecies::meadow(), 1.0, Vec::new())
			.with_grove_residency()
			.with_gpu_tufts();
		if y_range.x <= y_range.y && habitats.iter().any(|h| *h != GrassHabitat::Bare) {
			patch.population = Some(Arc::new(Population {
				origin,
				side_m,
				seed,
				habitats,
				climate: [0; 4],
				wet,
				heights,
				y_range,
				debug: false,
				coverage: 1.0,
			}));
		}
		patch
	}

	/// Add a continuous forest wash to a populated patch. Corner order is
	/// minimum, +X, +Z, maximum. Zero weights leave authored species alone.
	pub fn with_ground_weights(mut self, weights: [Vec4; 4]) -> Self {
		if let Some(pop) = &mut self.population {
			Arc::make_mut(pop).climate = weights.map(|w| {
				u32::from_le_bytes(
					(w.clamp(Vec4::ZERO, Vec4::ONE) * 255.).round().to_array().map(|v| v as u8),
				)
			});
		}
		self
	}

	pub fn with_population_debug(mut self) -> Self {
		if let Some(p) = &mut self.population {
			Arc::make_mut(p).debug = true;
		}
		self
	}

	/// An upper bound on sites, including GPU candidates which may be rejected.
	pub fn slot_count(&self) -> usize {
		self.population.as_ref().map_or(self.samples.len(), |_| SLOTS)
	}
}

impl Population {
	pub(crate) fn has_tall_beds(&self) -> bool {
		!self.debug
			&& (self
				.habitats
				.iter()
				.any(|h| matches!(h, GrassHabitat::Tall | GrassHabitat::Monster))
				|| self.wet.iter().any(|word| *word != 0))
	}

	pub(crate) fn bounds(&self, settings: &GrassFieldSettings) -> GrassBounds {
		// The tallest colony (monster) is bounded by 6 m, with a 2.5 m
		// footprint plus a margin for width, wind and player displacement.
		let h = 6.0;
		let pad = h
			+ 4.0 + vegetation_shaders::wesl::max_wind_displacement_m(
			h,
			settings.wind.strength_m,
			0.0,
		) + vegetation_shaders::wesl::max_parting_displacement_m(
			h,
			settings.parting.strength,
			0.0,
		);
		let end = self.origin + Vec2::splat(self.side_m);
		GrassBounds {
			min: Vec3::new(self.origin.x, self.y_range.x, self.origin.y) - Vec3::splat(pad),
			max: Vec3::new(end.x, self.y_range.y, end.y) + Vec3::splat(pad),
		}
	}

	/// Storage layout of PopulationTile in populate.wesl (scalar-aligned tail).
	pub(crate) fn encode(&self, offset: u32) -> Vec<u8> {
		let mut bytes = Vec::with_capacity(TILE_BYTES);
		let uniform = self.habitats.iter().all(|h| *h == self.habitats[4]);
		let flags = u32::from(uniform)
			| (u32::from(self.debug) << 1)
			| (u32::from(self.wet.iter().any(|w| *w != 0)) << 2);
		for word in [
			self.origin.x.to_bits(),
			self.origin.y.to_bits(),
			self.side_m.to_bits(),
			self.seed,
			offset,
			flags,
			self.coverage.to_bits(),
		]
		.into_iter()
		.chain(self.habitats.map(|h| h as u32))
		.chain(self.climate)
		.chain(self.wet)
		.chain(self.heights.iter().map(|y| y.to_bits()))
		{
			bytes.extend_from_slice(&word.to_le_bytes());
		}
		bytes
	}
}

/// One row of the shared recipe table. The canopy of a stand, its low
/// understorey and its accents have independent occupancy and growth.
/// Occupancy 1 fills every suitable site before tile coverage and visual LOD.
struct Layer {
	species: GrassSpecies,
	occupancy: f32,
	radius: f32,
}

fn layer(species: GrassSpecies, height: f32, occupancy: f32, radius: f32) -> Layer {
	Layer { species: species.with_coverage_height(height), occupancy, radius }
}

impl GrassHabitat {
	fn layers(self) -> [Layer; 3] {
		use GrassHabitat::*;
		use GrassSpecies as S;
		let mut coral = S::flowers();
		coral.palette.tip_rgb = Vec3::new(0.88, 0.13, 0.27);
		let low = layer(S::shade(), 0.52, 1.0, 2.5);
		let bloom = layer(S::flowers(), 0.86, 0.55, 0.8);
		let fern = layer(S::fern(), 1.48, 0.72, 0.52);
		match self {
			Bare => std::array::from_fn(|_| layer(S::meadow(), 0.0, 0.0, 0.0)),
			Meadow => [layer(S::flowers(), 0.79, 1.0, 2.28), low, bloom],
			Dry => [layer(S::dry(), 0.74, 0.60, 1.85), layer(S::dry(), 0.35, 0.65, 2.2), bloom],
			Tall => [layer(S::reed(), 1.83, 1.0, 1.90), low, layer(S::reed(), 2.30, 0.55, 0.8)],
			Monster => {
				[layer(S::monster(), 3.85, 0.80, 2.23), layer(S::shade(), 0.53, 0.6, 2.2), fern]
			}
			Coral => [layer(coral, 0.97, 1.0, 2.10), low, layer(coral, 1.44, 0.75, 0.8)],
			Fern => {
				[fern, layer(S::shade(), 0.64, 1.0, 2.48), layer(S::tropical(), 1.8, 0.65, 0.68)]
			}
			Tropical => [layer(S::tropical(), 1.14, 0.85, 1.94), low, fern],
			Scrub => [layer(S::dry(), 0.62, 0.32, 1.5), layer(S::shade(), 0.22, 0.40, 2.0), bloom],
		}
	}
}

/// Shared across all tiles. Three vec4s per growth recipe.
pub(crate) fn recipe_bytes() -> Vec<u8> {
	use GrassHabitat::*;
	let mut bytes = Vec::new();
	for (id, habitat) in [Bare, Meadow, Dry, Tall, Monster, Coral, Fern, Tropical, Scrub]
		.into_iter()
		.enumerate()
	{
		debug_assert_eq!(id, habitat as usize);
		for layer in habitat.layers() {
			let s = layer.species;
			let tip = s.palette.tip_rgb;
			for value in [
				s.height_m,
				s.width_m,
				layer.occupancy,
				layer.radius,
				s.bend,
				s.packed_form_taper(),
				s.stiffness,
				s.height_jitter,
				tip.x,
				tip.y,
				tip.z,
				0.0,
			] {
				bytes.extend_from_slice(&value.to_le_bytes());
			}
		}
	}
	bytes
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{GrassCatalogOp, GrassField, GrassGroveCatalog, GroveId};

	fn terrain(p: Vec2) -> Option<f32> {
		Some(p.x * 0.125 - p.y * 0.25)
	}

	#[test]
	fn beds_fill_both_layers_while_accents_and_dry_ground_stay_scattered() {
		use GrassHabitat::*;
		for habitat in [Meadow, Tall, Coral] {
			let [main, low, accents] = habitat.layers();
			assert_eq!([main.occupancy, low.occupancy], [1.0; 2]);
			assert!(accents.occupancy < 1.0);
		}
		for habitat in [Dry, Scrub] {
			assert!(habitat.layers().iter().all(|layer| layer.occupancy < 1.0));
		}
	}

	#[test]
	fn adjacent_tiles_share_samples_and_encode_compact_rows() {
		use GrassHabitat::*;
		let mut habitats = [Meadow; 9];
		habitats[8] = Coral;
		let left = GrassPatch::population(Vec2::splat(-100.), 100., 7, habitats, terrain);
		let right = GrassPatch::population(Vec2::new(0., -100.), 100., 7, [Coral; 9], terrain);
		let a = left.population.unwrap();
		let b = right.population.unwrap();
		for z in 0..GRID {
			assert_eq!(a.heights[z * GRID + GRID - 1], b.heights[z * GRID]);
		}
		let encoded = a.encode(900);
		let word = |i: usize| u32::from_le_bytes(encoded[i * 4..i * 4 + 4].try_into().unwrap());
		assert_eq!(encoded.len(), TILE_BYTES);
		assert_eq!(word(4), 900);
		assert_eq!(word(5), 0);
		assert_eq!(word(15), Coral as u32);
		assert_eq!(f32::from_bits(word(20 + WATER_WORDS)), 12.5);
		assert_eq!(b.encode(0)[20], 1);
		assert_eq!(recipe_bytes().len(), 9 * 3 * 48);
	}

	#[test]
	fn ground_sample_packing_matches_shader_channel_and_corner_order() {
		let tile = GrassPatch::population(Vec2::ZERO, 100., 7, [GrassHabitat::Meadow; 9], terrain)
			.with_ground_weights([Vec4::X, Vec4::Y, Vec4::Z, Vec4::W]);
		let bytes = tile.population.unwrap().encode(0);
		for corner in 0..4 {
			let start = 64 + corner * 4;
			assert_eq!(bytes[start..start + 4], (255u32 << (8 * corner)).to_le_bytes());
		}
	}

	#[test]
	fn water_mask_follows_the_same_inclusive_grid_as_the_bed() -> anyhow::Result<()> {
		let tile =
			GrassPatch::population_with_water(Vec2::ZERO, 32., 7, [GrassHabitat::Dry; 9], |p| {
				(p.y != 1.).then_some((-5., p.x == 32.))
			})
			.population
			.ok_or_else(|| anyhow::anyhow!("expected a populated patch"))?;
		let buffer = tile.encode(0);
		let word = |i: usize| u32::from_le_bytes(buffer[i * 4..i * 4 + 4].try_into().unwrap());
		assert_eq!(word(5) & 4, 4);
		assert_eq!(word(21), 1);
		assert_eq!(word(22), 0);
		assert_eq!(word(54), 1);
		assert_eq!(f32::from_bits(word(55)), -5.);
		Ok(())
	}

	#[test]
	fn holes_and_empty_stencils_do_not_invent_ground() {
		use GrassHabitat::*;
		for empty in [
			GrassPatch::population(Vec2::ZERO, 100., 0, [Meadow; 9], |_| None),
			GrassPatch::population(Vec2::ZERO, 100., 0, [Bare; 9], terrain),
		] {
			assert_eq!(empty.slot_count(), 0);
			assert!(empty.is_empty());
		}
		let tile =
			GrassPatch::population(Vec2::ZERO, 100., 0, [Tall; 9], |p| (p.x > 4.).then_some(70.));
		let bounds = tile.bounds(&GrassFieldSettings::default());
		assert!(bounds.min.y > 40. && bounds.max.y >= 76.);
		assert_eq!(tile.population.unwrap().heights[0], HOLE);
	}

	#[test]
	fn candidates_are_reserved_atomically_without_host_blades() {
		let patch = GrassPatch::population(Vec2::ZERO, 100., 0, [GrassHabitat::Meadow; 9], terrain);
		let mut settings = GrassFieldSettings::default();
		settings.max_blades = SLOTS as u32 - 1;
		assert!(GrassField::rebuild([&patch], &settings).is_empty());
		settings.max_blades += 1;
		let field = GrassField::rebuild([&patch], &settings);
		assert!(patch.samples.is_empty() && field.blades.is_empty());
		assert_eq!(field.slot_count(), SLOTS);
		let mut catalog = GrassGroveCatalog::render();
		let id = GroveId(2);
		catalog
			.apply([GrassCatalogOp::Admit { id, field: Arc::new(field), truncated_plants: 0 }], 1);
		assert_eq!(catalog.resident_blades(), SLOTS);
		assert!(catalog.encode_blades(&catalog.last_uploads[0]).is_empty());
		assert_eq!(catalog.last_write_bytes, TILE_BYTES as u64 + 48);
		catalog.apply([], 1);
		assert_eq!(catalog.last_writes, 0);
		assert!(catalog.last_uploads.is_empty());
		catalog.apply([GrassCatalogOp::Retire { id }], 1);
		assert_eq!(catalog.resident_blades(), 0);
	}
}
