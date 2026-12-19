//! Native directional cascade casting with descriptor-instanced geometry.

use bevy::pbr::{LightEntity, Shadow, ShadowBatchSetKey, ShadowBinKey, CORE_3D_SHADOW_MAP_FORMAT};
use bevy::prelude::*;
use bevy::render::mesh::allocator::MeshSlabs;
use bevy::render::render_phase::{
	BinnedRenderPhaseType, DrawFunctions, InputUniformIndex, ViewBinnedRenderPhases,
};
use bevy::render::render_resource::*;
use bevy::render::sync_world::MainEntity;
use bevy::render::view::ExtractedView;

use crate::gpu::{DrawTreeFoliageCommand, DrawTreeWoodCommand, TreePipelines};
use crate::plugin::{ExtractedTreeField, TreeFieldPresenter};
use vegetation_components::CanopyShadowMode;

pub(super) type DrawTreeWoodShadow =
	(bevy::render::render_phase::SetItemPipeline, DrawTreeWoodCommand);
pub(super) type DrawTreeFoliageShadow =
	(bevy::render::render_phase::SetItemPipeline, DrawTreeFoliageCommand);

/// Stored in resolution.w for the indirect finalizer. The orthographic
/// cascade viewport is the configured map resolution, independent of the window.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[repr(u32)]
pub(super) enum TreePass {
	Camera = 0,
	Full = 1,
	DetailedCrown = 2,
	Fitted = 3,
}

impl TreePass {
	fn cascade(mode: CanopyShadowMode, size: u32, cascade: u32) -> Self {
		match mode {
			CanopyShadowMode::Full => Self::Full,
			CanopyShadowMode::Proxy if size >= 1024 && cascade == 0 => Self::DetailedCrown,
			_ => Self::Fitted,
		}
	}

	pub(super) fn for_view(view: &ExtractedView, mode: CanopyShadowMode) -> Self {
		if view.target_format == CORE_3D_SHADOW_MAP_FORMAT {
			Self::cascade(mode, view.viewport.z, view.retained_view_entity.subview_index)
		} else {
			Self::Camera
		}
	}

	pub(super) fn fitted_wood(self) -> bool {
		matches!(self, Self::DetailedCrown | Self::Fitted)
	}

	pub(super) fn fitted_leaves(self) -> bool {
		self == Self::Fitted
	}
}

pub(super) fn proxy_pipeline(
	descriptor: RenderPipelineDescriptor,
	foliage: bool,
) -> RenderPipelineDescriptor {
	let mut depth = depth_pipeline(descriptor, foliage);
	depth.label = Some(if foliage { "tree_crown_proxy" } else { "tree_stem_proxy" }.into());
	depth.vertex.entry_point = Some("proxy_vertex".into());
	if let Some(fragment) = &mut depth.fragment {
		fragment.entry_point = Some("proxy_fragment".into());
	}
	depth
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
	descriptor.vertex.entry_point = Some("vertex".into());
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
	let mask = vegetation_grass_field::GroveDrawMask::shadow();
	for (view, light) in &views {
		if !matches!(light, LightEntity::Directional { .. }) {
			continue;
		}
		let Some(phase) = phases.get_mut(&view.retained_view_entity) else {
			continue;
		};
		for (render, main, kind) in &presenters {
			phase.remove(*main);
			let hidden = match kind {
				TreeFieldPresenter::Wood => mask.wood,
				TreeFieldPresenter::Foliage => mask.foliage,
			};
			if hidden || extracted.shadow_mode == CanopyShadowMode::Off {
				continue;
			}
			let pass = TreePass::for_view(view, extracted.shadow_mode);
			let (pipeline, draw_function, asset_id) = match kind {
				TreeFieldPresenter::Wood => (
					if pass.fitted_wood() { pipelines.wood_proxy } else { pipelines.wood_shadow },
					functions.id::<DrawTreeWoodShadow>(),
					AssetId::<Mesh>::default().untyped(),
				),
				TreeFieldPresenter::Foliage => (
					if pass.fitted_leaves() {
						pipelines.foliage_proxy
					} else {
						pipelines.foliage_shadow
					},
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
	// Keep real tuft and frond cutouts close, with the mid template.
	let lod = if uniform.resolution.w == TreePass::DetailedCrown as u32 as f32 {
		1
	} else {
		view.retained_view_entity.subview_index.min(2)
	};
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
	use super::{depth_pipeline, proxy_pipeline, CanopyShadowMode, TreePass};
	use bevy::pbr::CORE_3D_SHADOW_MAP_FORMAT;
	use bevy::prelude::*;
	use bevy::render::render_resource::BindGroupLayoutDescriptor;
	use vegetation_shaders::shadows::receive_layout;

	#[test]
	fn proxy_spends_detail_only_on_the_first_high_cascade() {
		for cascade in 0..4 {
			let low = TreePass::cascade(CanopyShadowMode::Proxy, 512, cascade);
			assert!(low.fitted_wood() && low.fitted_leaves());
			let high = TreePass::cascade(CanopyShadowMode::Proxy, 2048, cascade);
			assert!(high.fitted_wood());
			assert_eq!(high.fitted_leaves(), cascade > 0);
			assert_eq!(TreePass::cascade(CanopyShadowMode::Full, 2048, cascade), TreePass::Full);
		}
		assert!(!TreePass::Camera.fitted_wood() && !TreePass::Camera.fitted_leaves());
	}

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
		for is_crown in [false, true] {
			let fitted = proxy_pipeline(color.clone(), is_crown);
			assert_eq!(fitted.layout.len(), 1);
			assert_eq!(fitted.vertex.entry_point.as_deref(), Some("proxy_vertex"));
			let frag = fitted.fragment.ok_or_else(|| anyhow::anyhow!("missing proxy fragment"))?;
			assert_eq!(frag.entry_point.as_deref(), Some("proxy_fragment"));
			assert!(frag.targets.is_empty());
		}
		let foliage = depth_pipeline(color.clone(), true);
		assert_eq!(foliage.layout.len(), 1);
		assert_eq!(foliage.vertex.entry_point.as_deref(), Some("vertex"));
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
