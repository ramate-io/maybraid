//! Populate newly admitted grass tiles once, before any view selects their blades.

use std::collections::{HashMap, HashSet};

use bevy::prelude::*;
use bevy::render::render_resource::binding_types::{
	storage_buffer_read_only_sized, storage_buffer_sized,
};
use bevy::render::render_resource::{
	BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, Buffer,
	BufferInitDescriptor, BufferUsages, CachedComputePipelineId, CommandEncoder,
	ComputePassDescriptor, ComputePipelineDescriptor, PipelineCache, ShaderStages,
};
use bevy::render::renderer::RenderDevice;

use crate::catalog::{GroveEncodeStats, GroveId};
use crate::grove_catalog::{CatalogUpload, GrassGroveCatalog};
use crate::population::{recipe_bytes, Population, SLOTS};
use crate::shaders::POPULATE_SHADER;

pub(super) struct PopulatePipeline {
	layout: BindGroupLayoutDescriptor,
	pipeline: CachedComputePipelineId,
	recipes: Buffer,
}

impl PopulatePipeline {
	pub(super) fn new(device: &RenderDevice, cache: &PipelineCache, assets: &AssetServer) -> Self {
		let layout = BindGroupLayoutDescriptor::new(
			"grass_populate_layout",
			&BindGroupLayoutEntries::sequential(
				ShaderStages::COMPUTE,
				(
					storage_buffer_read_only_sized(false, None),
					storage_buffer_sized(false, None),
					storage_buffer_read_only_sized(false, None),
				),
			),
		);
		let pipeline = cache.queue_compute_pipeline(ComputePipelineDescriptor {
			label: Some("grass_populate".into()),
			layout: vec![layout.clone()],
			shader: assets.load(POPULATE_SHADER),
			entry_point: Some("populate".into()),
			..default()
		});
		let recipes = device.create_buffer_with_data(&BufferInitDescriptor {
			label: Some("grass_recipes"),
			contents: &recipe_bytes(),
			usage: BufferUsages::STORAGE,
		});
		Self { layout, pipeline, recipes }
	}
}

/// Retain only addresses while the pipeline compiles. Bind to the current blade
/// arena after growth and resolve fields again so a retired address is never written.
#[derive(Default)]
pub(super) struct PendingPopulations(HashMap<GroveId, CatalogUpload>);

impl PendingPopulations {
	pub(super) fn update(&mut self, catalog: &GrassGroveCatalog) {
		let live = |upload: &CatalogUpload| {
			catalog.upload_field(upload).is_some_and(|field| !field.populations.is_empty())
		};
		self.0.retain(|_, upload| live(upload));
		for upload in &catalog.last_uploads {
			if live(upload) {
				self.0.insert(upload.id, *upload);
			}
		}
	}

	fn drain(
		&mut self,
		catalog: &GrassGroveCatalog,
		mut submit: impl FnMut(u32, &Population),
	) -> u32 {
		let mut populated = HashSet::new();
		for (_, upload) in self.0.drain() {
			let Some(field) = catalog.upload_field(&upload) else {
				continue;
			};
			for (relative, population) in &field.populations {
				let offset = upload.blades.offset + *relative;
				// Multiple presenters can share one reserved field.
				if !populated.insert(offset) {
					continue;
				}
				submit(offset, population);
			}
		}
		populated.len() as u32
	}

	/// Return false while selection must wait for population.
	pub(super) fn dispatch(
		&mut self,
		encoder: &mut CommandEncoder,
		device: &RenderDevice,
		cache: &PipelineCache,
		populate: &PopulatePipeline,
		catalog: &GrassGroveCatalog,
		blades: &Buffer,
		stats: Option<&mut GroveEncodeStats>,
	) -> bool {
		if self.0.is_empty() {
			return true;
		}
		let Some(pipeline) = cache.get_compute_pipeline(populate.pipeline) else {
			return false;
		};
		let layout = cache.get_bind_group_layout(&populate.layout);
		let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
			label: Some("grass_populate"),
			..default()
		});
		pass.set_pipeline(pipeline);
		let dispatches = self.drain(catalog, |offset, population| {
			let tile = device.create_buffer_with_data(&BufferInitDescriptor {
				label: Some("grass_tile"),
				contents: &population.encode(offset),
				usage: BufferUsages::STORAGE,
			});
			let group = device.create_bind_group(
				Some("grass_populate_bg"),
				&layout,
				&BindGroupEntries::sequential((
					tile.as_entire_buffer_binding(),
					blades.as_entire_buffer_binding(),
					populate.recipes.as_entire_buffer_binding(),
				)),
			);
			pass.set_bind_group(0, &group, &[]);
			pass.dispatch_workgroups(SLOTS.div_ceil(64) as u32, 1, 1);
		});
		if *super::audit::ENABLED {
			bevy::log::info!(
				"grass population generation={} dispatches={dispatches}",
				catalog.generation
			);
		}
		if let Some(stats) = stats {
			stats.passes += 1;
			stats.dispatches += dispatches;
		}
		true
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::{GrassCatalogOp, GrassField, GrassFieldSettings, GrassHabitat, GrassPatch};
	use std::sync::Arc;

	#[test]
	fn pending_tiles_survive_growth_and_skip_reused_and_retired_addresses() {
		let mut catalog = GrassGroveCatalog::render();
		let mut pending = PendingPopulations::default();
		let tile =
			GrassPatch::population(Vec2::ZERO, 100.0, 42, [GrassHabitat::Meadow; 9], |_| Some(0.0));
		let prefix = GrassPatch::from_roots(1, [Vec3::ZERO]);
		let admit = |id, patches: &[&GrassPatch]| GrassCatalogOp::Admit {
			id: GroveId(id),
			field: Arc::new(GrassField::rebuild(
				patches.iter().copied(),
				&GrassFieldSettings::default(),
			)),
			truncated_plants: 0,
		};
		catalog.apply([admit(1, &[&tile]), admit(2, &[&tile])], 16);
		pending.update(&catalog);

		// The pipeline is still compiling. Reuse the first tile's slot for a CPU
		// blade and force growth with a mixed field above the second tile.
		catalog.apply(
			[
				GrassCatalogOp::Retire { id: GroveId(1) },
				admit(3, &[&prefix]),
				admit(4, &[&prefix, &tile, &tile]),
				admit(5, &[&tile]),
				GrassCatalogOp::Retire { id: GroveId(5) },
			],
			16,
		);
		pending.update(&catalog);

		let mut offsets = Vec::new();
		assert_eq!(pending.drain(&catalog, |offset, _| offsets.push(offset)), 3);
		offsets.sort_unstable();
		let slots = SLOTS as u32;
		assert_eq!(offsets, [slots, 2 * slots + 1, 3 * slots + 1]);
		assert_eq!(pending.drain(&catalog, |_, _| {}), 0);
	}
}
