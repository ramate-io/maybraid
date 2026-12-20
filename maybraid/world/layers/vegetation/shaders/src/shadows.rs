//! One set of Bevy view, light, shadow and fog bindings per camera.
//! Shared by descriptor vegetation colour pipelines at group 1. Depth-only
//! caster pipelines must omit the group to avoid sampling their render target.

use bevy::ecs::system::SystemParamItem;
use bevy::pbr::{
	FogMeta, GpuFog, GpuLights, LightMeta, ShadowSamplers, ViewFogUniformOffset,
	ViewLightsUniformOffset, ViewShadowBindings,
};
use bevy::prelude::*;
use bevy::render::render_phase::{
	PhaseItem, RenderCommand, RenderCommandResult, TrackedRenderPass,
};
use bevy::render::render_resource::binding_types::{sampler, texture_2d_array, uniform_buffer};
use bevy::render::render_resource::*;
use bevy::render::renderer::{RenderDevice, RenderQueue};
use bevy::render::view::{ViewUniform, ViewUniformOffset, ViewUniforms};
use bevy::render::{Render, RenderApp, RenderSystems};

pub struct ShadowReceiverPlugin;

impl Plugin for ShadowReceiverPlugin {
	fn build(&self, app: &mut App) {
		if let Some(render_app) = app.get_sub_app_mut(RenderApp) {
			render_app.insert_resource(ShadowReceiverLayout(receive_layout())).add_systems(
				Render,
				prepare_receive_bindings.in_set(RenderSystems::PrepareBindGroups),
			);
		}
	}
}

#[derive(Resource)]
pub struct ShadowReceiverLayout(pub BindGroupLayoutDescriptor);

pub fn receive_layout() -> BindGroupLayoutDescriptor {
	BindGroupLayoutDescriptor::new(
		"vegetation_directional_shadows",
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

#[derive(Component)]
pub struct VegetationShadowReceive {
	bind_group: BindGroup,
	view_offset: u32,
	lights_offset: u32,
	fog_offset: u32,
}

fn prepare_receive_bindings(
	mut commands: Commands,
	device: Res<RenderDevice>,
	queue: Res<RenderQueue>,
	cache: Res<PipelineCache>,
	layout: Res<ShadowReceiverLayout>,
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
	let (Some(view_binding), Some(light_binding)) =
		(uniforms.uniforms.binding(), lights.view_gpu_lights.binding())
	else {
		return;
	};
	// Bevy only allocates fog uniforms for views carrying DistanceFog. A zeroed
	// native GpuFog has mode Off, so other cameras still use this same pipeline.
	if no_fog.buffer().is_none() {
		no_fog.set_label(Some("vegetation_no_distance_fog"));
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
			Some("vegetation_directional_shadow_receive"),
			&cache.get_bind_group_layout(&layout.0),
			&BindGroupEntries::sequential((
				view_binding.clone(),
				light_binding.clone(),
				&shadows.directional_light_depth_texture_view,
				&samplers.directional_light_comparison_sampler,
				fog_binding,
			)),
		);
		commands.entity(entity).insert(VegetationShadowReceive {
			bind_group,
			view_offset: view.offset,
			lights_offset: lights.offset,
			fog_offset,
		});
	}
}

pub struct SetVegetationShadowReceive;

impl<P: PhaseItem> RenderCommand<P> for SetVegetationShadowReceive {
	type Param = ();
	type ViewQuery = &'static VegetationShadowReceive;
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
