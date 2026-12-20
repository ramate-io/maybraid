//! Swap only the draw lists around camera execution. Keep attachment clears,
//! sky, shadows, preparation, retained bins and all non-opaque phases intact.
use bevy::{
	core_pipeline::{
		core_3d::{AlphaMask3d, Opaque3d},
		prepass::{AlphaMask3dPrepass, Opaque3dPrepass},
		schedule::camera_driver,
	},
	prelude::*,
	render::{
		batching::gpu_preprocessing::GpuPreprocessingMode,
		render_phase::{BinnedPhaseItem, ViewBinnedRenderPhases},
		renderer::RenderGraph,
		RenderApp,
	},
};

pub(super) fn install(app: &mut App, empty: bool) {
	let Some(render) = app.get_sub_app_mut(RenderApp) else { return };
	suppress::<Opaque3d>(render);
	suppress::<AlphaMask3d>(render);
	if empty {
		suppress::<Opaque3dPrepass>(render);
		suppress::<AlphaMask3dPrepass>(render);
	}
}

#[derive(Resource)]
struct Saved<P: BinnedPhaseItem>(ViewBinnedRenderPhases<P>);

fn suppress<P: BinnedPhaseItem>(app: &mut SubApp) {
	app.insert_resource(Saved::<P>(default())).add_systems(
		RenderGraph,
		(hide::<P>.before(camera_driver), restore::<P>.after(camera_driver)),
	);
}

fn hide<P: BinnedPhaseItem>(
	mut phases: ResMut<ViewBinnedRenderPhases<P>>,
	mut saved: ResMut<Saved<P>>,
) {
	saved.0.retain(|id, _| phases.contains_key(id));
	for id in phases.keys() {
		saved.0.prepare_for_new_frame(*id, GpuPreprocessingMode::None);
	}
	std::mem::swap(&mut *phases, &mut saved.0);
}

fn restore<P: BinnedPhaseItem>(
	mut phases: ResMut<ViewBinnedRenderPhases<P>>,
	mut saved: ResMut<Saved<P>>,
) {
	std::mem::swap(&mut *phases, &mut saved.0);
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::core_pipeline::core_3d::{Opaque3dBatchSetKey, Opaque3dBinKey};
	use bevy::ecs::system::RunSystemOnce;
	use bevy::render::{
		render_phase::{BinnedRenderPhaseType, DrawFunctionId, InputUniformIndex},
		render_resource::CachedRenderPipelineId,
		sync_world::MainEntity,
		view::RetainedViewEntity,
	};

	#[test]
	fn camera_keeps_view_and_regains_retained_draws() {
		let mut world = World::new();
		let main = MainEntity::from(Entity::PLACEHOLDER);
		let id = RetainedViewEntity::new(main, None, 0);
		let mut phases = ViewBinnedRenderPhases::<Opaque3d>::default();
		phases.prepare_for_new_frame(id, GpuPreprocessingMode::None);
		phases.get_mut(&id).unwrap().add(
			Opaque3dBatchSetKey {
				pipeline: CachedRenderPipelineId::INVALID,
				draw_function: DrawFunctionId(0),
				material_bind_group_index: None,
				lightmap_slab: None,
				slabs: default(),
			},
			Opaque3dBinKey { asset_id: AssetId::<Mesh>::default().untyped() },
			(Entity::PLACEHOLDER, main),
			InputUniformIndex::default(),
			BinnedRenderPhaseType::NonMesh,
		);
		world.insert_resource(phases);
		world.insert_resource(Saved::<Opaque3d>(default()));
		for _ in 0..2 {
			world.run_system_once(hide::<Opaque3d>).unwrap();
			assert!(world.resource::<ViewBinnedRenderPhases<Opaque3d>>()[&id].is_empty());
			world.run_system_once(restore::<Opaque3d>).unwrap();
			assert_eq!(
				world.resource::<ViewBinnedRenderPhases<Opaque3d>>()[&id].non_mesh_items.len(),
				1
			);
		}
		world.resource_mut::<ViewBinnedRenderPhases<Opaque3d>>().remove(&id);
		world.run_system_once(hide::<Opaque3d>).unwrap();
		assert!(world.resource::<ViewBinnedRenderPhases<Opaque3d>>().is_empty());
	}
}
