//! Native directional cascade casting and Bevy light, shadow, and distance fog bindings.
//!
//! Geometry remains descriptor-instanced; no per-branch or per-leaf mesh exists.

use bevy::ecs::system::SystemParamItem;
use bevy::pbr::CORE_3D_SHADOW_MAP_FORMAT;
use bevy::pbr::{
	FogMeta, GpuFog, GpuLights, LightEntity, LightMeta, Shadow, ShadowBatchSetKey, ShadowBinKey,
	ShadowSamplers, ViewFogUniformOffset, ViewLightsUniformOffset, ViewShadowBindings,
};
use bevy::prelude::*;
use bevy::render::mesh::allocator::MeshSlabs;
use bevy::render::render_phase::{
	BinnedRenderPhaseType, DrawFunctions, InputUniformIndex, PhaseItem, RenderCommand,
	RenderCommandResult, TrackedRenderPass, ViewBinnedRenderPhases,
};
use bevy::render::render_resource::binding_types::{sampler, texture_2d_array, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::sync_world::MainEntity;
use bevy::render::view::{ExtractedView, ViewUniform, ViewUniformOffset, ViewUniforms};

use crate::gpu::{DrawTreeFoliageCommand, DrawTreeWoodCommand, TreePipelines};
use crate::plugin::{ExtractedTreeField, TreeFieldPresenter};

pub(super) type DrawTreeWoodShadow =
	(bevy::render::render_phase::SetItemPipeline, DrawTreeWoodCommand);
pub(super) type DrawTreeFoliageShadow =
	(bevy::render::render_phase::SetItemPipeline, DrawTreeFoliageCommand);

pub(super) fn receive_layout() -> BindGroupLayoutDescriptor {
	BindGroupLayoutDescriptor::new(
		"tree_directional_shadows",
		&BindGroupLayoutEntries::sequential(
			ShaderStages::FRAGMENT,
			(
				uniform_buffer::<ViewUniform>(true),
				uniform_buffer::<GpuLights>(true),
				texture_2d_array(TextureSampleType::Depth),
				sampler(SamplerBindingType::Comparison),
				uniform_buffer::<GpuFog>(true),
			),
		),
	)
}

pub(super) fn depth_pipeline(
	mut descriptor: RenderPipelineDescriptor,
	foliage: bool,
) -> RenderPipelineDescriptor {
	descriptor.label =
		Some(if foliage { "tree_foliage_shadow" } else { "tree_wood_shadow" }.into());
	// Shadow entrypoints use only geometry group 0; they never sample the map
	// currently being written, including when foliage applies its alpha mask.
	descriptor.layout.truncate(1);
	descriptor.multisample = MultisampleState::default();
	descriptor
		.vertex
		.shader_defs
		.push(bevy::shader::ShaderDefVal::Bool("TREE_SHADOW_DEPTH".into(), true));
	if let Some(fragment) = &mut descriptor.fragment {
		fragment.entry_point = Some("shadow_fragment".into());
		fragment.targets.clear();
		fragment
			.shader_defs
			.push(bevy::shader::ShaderDefVal::Bool("TREE_SHADOW_DEPTH".into(), true));
	}
	if let Some(depth) = &mut descriptor.depth_stencil {
		depth.format = CORE_3D_SHADOW_MAP_FORMAT;
	}
	descriptor
}

#[derive(Component)]
pub(super) struct TreeShadowReceive {
	bind_group: BindGroup,
	view_offset: u32,
	lights_offset: u32,
	fog_offset: u32,
}

pub(super) fn prepare_receive_bindings(
	mut commands: Commands,
	device: Res<RenderDevice>,
	queue: Res<RenderQueue>,
	cache: Res<PipelineCache>,
	pipelines: Option<Res<TreePipelines>>,
	uniforms: Res<ViewUniforms>,
	lights: Res<LightMeta>,
	fog: Res<FogMeta>,
	mut no_fog: Local<UniformBuffer<GpuFog>>,
	samplers: Res<ShadowSamplers>,
	views: Query<(
		Entity,
		&ViewShadowBindings,
		&ViewUniformOffset,
		&ViewLightsUniformOffset,
		Option<&ViewFogUniformOffset>,
	)>,
) {
	let Some(pipelines) = pipelines else {
		return;
	};
	let (Some(view_binding), Some(light_binding)) =
		(uniforms.uniforms.binding(), lights.view_gpu_lights.binding())
	else {
		return;
	};
	// Bevy only allocates fog uniforms for views carrying DistanceFog. A zeroed
	// native GpuFog has mode Off, so other cameras still use this same pipeline.
	if no_fog.buffer().is_none() {
		no_fog.set_label(Some("tree_no_distance_fog"));
		no_fog.write_buffer(&device, &queue);
	}
	let Some(no_fog_binding) = no_fog.binding() else {
		return;
	};
	for (entity, shadows, view, lights, fog_offset) in &views {
		let (fog_binding, fog_offset) = match (fog_offset, fog.gpu_fogs.binding()) {
			(Some(offset), Some(binding)) => (binding, offset.offset),
			_ => (no_fog_binding.clone(), 0),
		};
		let bind_group = device.create_bind_group(
			Some("tree_directional_shadow_receive"),
			&cache.get_bind_group_layout(&pipelines.shadow_receive_layout),
			&BindGroupEntries::sequential((
				view_binding.clone(),
				light_binding.clone(),
				&shadows.directional_light_depth_texture_view,
				&samplers.directional_light_comparison_sampler,
				fog_binding,
			)),
		);
		commands.entity(entity).insert(TreeShadowReceive {
			bind_group,
			view_offset: view.offset,
			lights_offset: lights.offset,
			fog_offset,
		});
	}
}

pub(super) struct SetTreeShadowReceive;

impl<P: PhaseItem> RenderCommand<P> for SetTreeShadowReceive {
	type Param = ();
	type ViewQuery = &'static TreeShadowReceive;
	type ItemQuery = ();
	fn render<'w>(
		_item: &P,
		view: bevy::ecs::query::ROQueryItem<'w, '_, Self::ViewQuery>,
		_entity: Option<bevy::ecs::query::ROQueryItem<'w, '_, Self::ItemQuery>>,
		_param: SystemParamItem<'w, '_, Self::Param>,
		pass: &mut TrackedRenderPass<'w>,
	) -> RenderCommandResult {
		pass.set_bind_group(
			1,
			&view.bind_group,
			&[view.view_offset, view.lights_offset, view.fog_offset],
		);
		RenderCommandResult::Success
	}
}

pub(super) fn queue_shadows(
	pipelines: Option<Res<TreePipelines>>,
	extracted: Option<Res<ExtractedTreeField>>,
	mut phases: ResMut<ViewBinnedRenderPhases<Shadow>>,
	draw_functions: Res<DrawFunctions<Shadow>>,
	views: Query<(&ExtractedView, &LightEntity)>,
	presenters: Query<(Entity, &MainEntity, &TreeFieldPresenter)>,
) {
	let (Some(pipelines), Some(extracted)) = (pipelines, extracted) else {
		return;
	};
	let functions = draw_functions.read();
	for (view, light) in &views {
		if !matches!(light, LightEntity::Directional { .. }) {
			continue;
		}
		let Some(phase) = phases.get_mut(&view.retained_view_entity) else {
			continue;
		};
		for (render, main, kind) in &presenters {
			phase.remove(*main);
			if !extracted.shadow_mode.canopy_casts() {
				continue;
			}
			let (pipeline, draw_function, asset_id) = match kind {
				TreeFieldPresenter::Wood => (
					pipelines.wood_shadow,
					functions.id::<DrawTreeWoodShadow>(),
					AssetId::<Mesh>::default().untyped(),
				),
				TreeFieldPresenter::Foliage => (
					pipelines.foliage_shadow,
					functions.id::<DrawTreeFoliageShadow>(),
					AssetId::<StandardMaterial>::default().untyped(),
				),
			};
			phase.add(
				ShadowBatchSetKey {
					pipeline,
					draw_function,
					material_bind_group_index: None,
					slabs: MeshSlabs::default(),
				},
				ShadowBinKey { asset_id },
				(render, *main),
				InputUniformIndex::default(),
				BinnedRenderPhaseType::NonMesh,
			);
		}
	}
}

/// Directional cascades cull in light clip space, never by distance from the
/// synthetic light camera. The cascade index provides a bounded caster LOD.
pub(super) fn visible_groves(
	view: &ExtractedView,
	uniform: &vegetation_shaders::wesl::GrassViewUniform,
	catalog: &crate::TreeGroveCatalog,
	wind_strength: f32,
) -> Vec<vegetation_grass_field::VisibleGrove> {
	use vegetation_grass_field::{GroveVisibleSpan, VisibleGrove, WorldFrustum};
	let mut frustum = WorldFrustum::from_clip(uniform.clip_from_world);
	// Reverse-Z near plane is row3-row2. Directional casters may lie
	// upstream of that plane and still shadow receivers inside the cascade.
	frustum.planes[5] = Vec4::ZERO;
	let pad = Vec3::splat((wind_strength.abs() * 1.2).max(0.5));
	let lod = view.retained_view_entity.subview_index.min(2);
	catalog
		.live_records()
		.filter_map(|(id, record)| {
			(record.is_active()
				&& frustum.contains_aabb(record.aabb_min - pad, record.aabb_max + pad))
			.then_some(VisibleGrove {
				id,
				lod,
				content_gen: record.content_gen,
				span: GroveVisibleSpan {
					branch_off: record.branch_off,
					branch_count: record.branch_count,
					leaf_off: record.leaf_off,
					leaf_count: record.leaf_count,
					lod,
				},
			})
		})
		.collect()
}

#[cfg(test)]
mod tests {
	use crate::gpu::shadows::{depth_pipeline, receive_layout};
	use bevy::pbr::CORE_3D_SHADOW_MAP_FORMAT;
	use bevy::prelude::*;
	use bevy::render::render_resource::BindGroupLayoutDescriptor;

	#[test]
	fn cascade_pipeline_cannot_bind_the_shadow_atlas_it_writes() -> anyhow::Result<()> {
		let geometry = BindGroupLayoutDescriptor::new("test_tree_geometry", &[]);
		let color = crate::gpu::opaque_descriptor(
			"test_tree",
			Handle::default(),
			vec![geometry, receive_layout()],
		);
		assert_eq!(
			color.fragment.as_ref().and_then(|fragment| fragment.entry_point.as_deref()),
			Some("fragment")
		);
		let foliage = depth_pipeline(color.clone(), true);
		assert_eq!(foliage.layout.len(), 1);
		assert_eq!(foliage.multisample.count, 1);
		assert!(!foliage.multisample.alpha_to_coverage_enabled);
		let fragment =
			foliage.fragment.ok_or_else(|| anyhow::anyhow!("missing alpha-mask fragment"))?;
		assert_eq!(fragment.entry_point.as_deref(), Some("shadow_fragment"));
		assert!(fragment.targets.is_empty());
		let depth = foliage
			.depth_stencil
			.ok_or_else(|| anyhow::anyhow!("missing cascade depth target"))?;
		assert_eq!(depth.format, CORE_3D_SHADOW_MAP_FORMAT);
		let wood = depth_pipeline(color, false);
		assert_eq!(wood.layout.len(), 1);
		assert_eq!(
			wood.fragment.as_ref().and_then(|fragment| fragment.entry_point.as_deref()),
			Some("shadow_fragment")
		);
		assert!(wood.vertex.shader_defs.iter().any(
			|def| matches!(def, bevy::shader::ShaderDefVal::Bool(name, true) if name == "TREE_SHADOW_DEPTH")
		));
		Ok(())
	}
}
