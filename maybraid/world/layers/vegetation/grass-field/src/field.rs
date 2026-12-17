//! Persistent field: compact descriptors, not expanded meshes.

use bevy::prelude::*;
use vegetation_shaders::wesl::{BladeDescriptor, GrassPatchHeader, LodThresholds, WindInputs};

use crate::bounds::GrassBounds;
use crate::parting::GrassPartingSettings;
use crate::patch::GrassPatch;

/// Tunables for GPU list capacities and wind. Authoring budgets live here, not in WESL.
#[derive(Resource, Clone, Debug)]
pub struct GrassFieldSettings {
	pub max_blades: u32,
	pub max_per_lod: u32,
	pub wind: WindInputs,
	pub lod: LodThresholds,
	/// Optional inspection bands for the grove playground.
	pub grove_lod_override: Option<LodThresholds>,
	pub diagnostics: bool,
	/// When set, select/draw use this time instead of `Time` (deterministic captures).
	pub freeze_time_s: Option<f32>,
	pub parting: GrassPartingSettings,
}

impl GrassFieldSettings {
	pub fn from_env() -> Self {
		let mut settings = Self::default();
		settings.diagnostics = std::env::var_os("MAYBRAID_GRASS_DIAGNOSTICS").is_some();
		settings
	}

	pub fn keep_fraction(&self, total_blades: u32) -> f32 {
		if total_blades == 0 {
			return 1.0;
		}
		(self.max_per_lod as f32 / total_blades as f32).min(1.0)
	}
}

impl Default for GrassFieldSettings {
	fn default() -> Self {
		Self {
			max_blades: 1_048_576,
			max_per_lod: 1_048_576,
			wind: WindInputs::gentle_botw(0.0),
			lod: LodThresholds::field_default(),
			grove_lod_override: None,
			diagnostics: false,
			freeze_time_s: None,
			parting: GrassPartingSettings::default(),
		}
	}
}

/// CPU mirror of the persistent GPU blade/patch buffers.
#[derive(Resource, Clone, Debug, Default)]
pub struct GrassField {
	pub gpu_reservation: Option<std::sync::Arc<crate::GrassGpuReservation>>,
	pub blades: Vec<BladeDescriptor>,
	/// CPU-authored descriptors occupy the prefix. GPU populations own disjoint
	/// ranges after it, with offsets relative to the leased field.
	pub(crate) populations: Vec<(u32, std::sync::Arc<crate::Population>)>,
	pub patches: Vec<GrassPatchHeader>,
	pub bounds: GrassBounds,
	pub generation: u64,
	pub grove_residency: bool,
}

impl GrassField {
	pub fn rebuild<'a>(
		patches: impl IntoIterator<Item = &'a GrassPatch>,
		settings: &GrassFieldSettings,
	) -> Self {
		let patches: Vec<_> = patches.into_iter().collect();
		let gpu_reservation =
			if patches.len() == 1 { patches[0].gpu_reservation.clone() } else { None };
		let grove_residency = patches.iter().any(|patch| patch.grove_residency);
		let mut blades = Vec::new();
		let mut headers = Vec::new();
		let mut bounds = GrassBounds::empty();
		for patch in patches.iter().copied().filter(|p| p.population.is_none()) {
			if blades.len() as u32 >= settings.max_blades {
				break;
			}
			let mut desc = patch.descriptors();
			let remaining = settings.max_blades as usize - blades.len();
			if desc.len() > remaining {
				desc.truncate(remaining);
			}
			let header = patch.header(blades.len() as u32, desc.len() as u32, settings);
			bounds = bounds.union(patch.bounds(settings));
			blades.extend(desc);
			headers.push(header);
		}
		let mut populations = Vec::new();
		let mut next = blades.len();
		for patch in patches {
			let Some(population) = &patch.population else { continue };
			if patch.is_empty() || next + crate::population::SLOTS > settings.max_blades as usize {
				continue;
			}
			let header = patch.header(next as u32, crate::population::SLOTS as u32, settings);
			let mut population = population.clone();
			if header.coverage != 1.0 {
				std::sync::Arc::make_mut(&mut population).coverage = header.coverage;
			}
			populations.push((next as u32, population));
			headers.push(header);
			bounds = bounds.union(patch.bounds(settings));
			next += crate::population::SLOTS;
		}
		Self {
			blades,
			populations,
			patches: headers,
			bounds,
			generation: 0,
			grove_residency,
			gpu_reservation,
		}
	}

	pub fn with_generation(mut self, generation: u64) -> Self {
		self.generation = generation;
		self
	}

	pub fn slot_count(&self) -> usize {
		self.blades.len() + self.populations.len() * crate::population::SLOTS
	}

	pub fn is_empty(&self) -> bool {
		self.slot_count() == 0
	}
}
