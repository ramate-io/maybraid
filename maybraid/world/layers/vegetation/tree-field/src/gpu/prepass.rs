//! Depth participation for the camera's existing depth-only prepass.
//! Mirror retained, unmasked presenters. Never build a second selection.
use super::*;
use bevy::core_pipeline::prepass::{
	Opaque3dPrepass, OpaqueNoLightmap3dBatchSetKey, OpaqueNoLightmap3dBinKey, ViewPrepassTextures,
};
use bevy::render::occlusion_culling::OcclusionCulling;
use bevy::render::sync_world::MainEntity;
use vegetation_shaders::shadows::VegetationShadowReceive;

type WoodDepth = (SetItemPipeline, DrawTreeWoodCommand<true>);
type LeafDepth = (SetItemPipeline, DrawTreeFoliageCommand<true>);

pub(super) fn install(app: &mut SubApp) {
	app.add_render_command::<Opaque3dPrepass, WoodDepth>()
		.add_render_command::<Opaque3dPrepass, LeafDepth>()
		.add_systems(RenderGraph, mirror.after(tree_compute).before(camera_driver));
}

// Non-mesh items have no batched instance data. Mirror them just before the
// cameras run, once the real view attachments and pipeline readiness are known.
fn mirror(
	mut depths: ResMut<ViewBinnedRenderPhases<Opaque3dPrepass>>,
	opaque: Res<ViewBinnedRenderPhases<Opaque3d>>,
	draws: Res<DrawFunctions<Opaque3dPrepass>>,
	pipelines: Option<Res<TreePipelines>>,
	cache: Res<PipelineCache>,
	mut state: ResMut<TreeGpuState>,
	views: Query<
		(&ExtractedView, &Msaa, &ViewPrepassTextures),
		(With<VegetationShadowReceive>, Without<OcclusionCulling>),
	>,
	mut previous: Local<Vec<(RetainedViewEntity, MainEntity)>>,
) {
	for (id, main) in previous.drain(..) {
		if let Some(phase) = depths.get_mut(&id) {
			phase.remove(main);
		}
	}
	for work in state.views.values_mut() {
		*work.early_leaves.get_mut() = false;
	}
	let Some(pipelines) = pipelines else { return };
	for (view, msaa, attachments) in &views {
		if msaa.samples() != 1
			|| attachments.depth.is_none()
			|| attachments.normal.is_some()
			|| attachments.motion_vectors.is_some()
			|| attachments.deferred.is_some()
			|| attachments.deferred_lighting_pass_id.is_some()
		{
			continue;
		}
		let id = view.retained_view_entity;
		let (Some(work), Some(source), Some(target)) =
			(state.views.get(&id), opaque.get(&id), depths.get_mut(&id))
		else {
			continue;
		};
		if work.pass != TreePass::Camera
			|| work.partition == Partition::Crowns
			|| work.selection.pending
		{
			continue;
		}
		for ((key, bin), items) in &source.non_mesh_items {
			let Some(&pipeline) = pipelines.early.get(&key.pipeline) else { continue };
			// The main command also requires the local coverage pipeline.
			// Never occlude a surface whose matching color draw would skip.
			let coverage = pipelines.coverage.get(&key.pipeline);
			if [Some(&pipeline), Some(&key.pipeline), coverage]
				.into_iter()
				.flatten()
				.any(|id| cache.get_render_pipeline(*id).is_none())
			{
				continue;
			}
			let draw_function = if coverage.is_some() {
				draws.read().id::<LeafDepth>()
			} else {
				draws.read().id::<WoodDepth>()
			};
			for (&main, &render) in &items.entities {
				target.add(
					OpaqueNoLightmap3dBatchSetKey {
						pipeline,
						draw_function,
						slabs: MeshSlabs::default(),
						material_bind_group_index: None,
					},
					OpaqueNoLightmap3dBinKey { asset_id: bin.asset_id },
					(render, main),
					InputUniformIndex::default(),
					BinnedRenderPhaseType::NonMesh,
				);
				previous.push((id, main));
			}
		}
	}
}
