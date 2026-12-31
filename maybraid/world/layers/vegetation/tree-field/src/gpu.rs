//! Render-world compute compaction, indirect args, and opaque wood/foliage draws.

mod audit;
mod crown;
mod paint;
use paint::Partition;
mod prepass;
mod shadows;
use shadows::TreePass;

use bevy::pbr::CORE_3D_SHADOW_MAP_FORMAT;

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;

use bevy::core_pipeline::core_3d::{
	Opaque3d, Opaque3dBatchSetKey, Opaque3dBinKey, CORE_3D_DEPTH_FORMAT,
};
use bevy::core_pipeline::schedule::camera_driver;
use bevy::ecs::system::{lifetimeless::SRes, SystemParamItem};
use bevy::mesh::VertexBufferLayout;
use bevy::prelude::*;
use bevy::render::camera::{DirtySpecializations, PendingQueues};
use bevy::render::mesh::allocator::MeshSlabs;
use bevy::render::render_phase::{
	AddRenderCommand, BinnedRenderPhaseType, DrawFunctions, InputUniformIndex, PhaseItem,
	RenderCommand, RenderCommandResult, SetItemPipeline, TrackedRenderPass, ViewBinnedRenderPhases,
};
use bevy::render::render_resource::binding_types::{
	storage_buffer_read_only_sized, storage_buffer_sized, uniform_buffer,
};
use bevy::render::render_resource::{
	BindGroup, BindGroupEntries, BindGroupLayoutDescriptor, BindGroupLayoutEntries, Buffer,
	BufferDescriptor, BufferInitDescriptor, BufferUsages, CachedComputePipelineId,
	CachedPipelineState, CachedRenderPipelineId, Canonical, ColorTargetState, ColorWrites,
	CompareFunction, ComputePassDescriptor, ComputePipelineDescriptor, DepthStencilState,
	DownlevelFlags, FragmentState, IndexFormat, MultisampleState, PipelineCache, PrimitiveState,
	RenderPipeline, RenderPipelineDescriptor, ShaderStages, Specializer, SpecializerKey,
	TextureFormat, Variants, VertexAttribute, VertexFormat, VertexState, VertexStepMode,
};
use bevy::render::renderer::{
	RenderAdapter, RenderContext, RenderDevice, RenderGraph, RenderQueue,
};
use bevy::render::sync_world::MainEntityHashSet;
use bevy::render::view::{ExtractedView, RenderVisibleEntities, RetainedViewEntity, ViewTarget};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use vegetation_components::CanopyShadowMode;
use vegetation_grass_field::{
	cull_woody_groves, encode_arena_copies, grow_list_buffers, grow_storage_buffer, remember_bands,
	select_dispatch_size, stage_buffer_write, upload_visible_spans, CatalogApply,
	GrassGpuCapability, GrassGpuMode, GroveEncodeStats, GroveId, GroveRetainPolicy, GroveSubmit,
	GroveVisibleSpan, PendingBufferCopy, PendingBufferWrite, RetainedGroveFrame,
	INITIAL_LIST_ITEMS,
};

use vegetation_shaders::shadows::{
	SetVegetationShadowReceive, ShadowReceiverLayout, ShadowReceiverPlugin,
};
use vegetation_shaders::wesl::{
	GrassDrawParams, GrassViewUniform, LodThresholds, DRAW_INDEXED_INDIRECT_STRIDE,
};

use crate::catalog::{TreeCatalogOps, TreeGroveCatalog};
use crate::diagnostics::{
	TreeFieldStats, TreeGpuDiagnostics, TreeGpuSnapshot, TreeViewBufferStats,
};
use crate::layout::{
	WoodLod, BRANCH_DESCRIPTOR_STRIDE, LEAF_DESCRIPTOR_STRIDE, PLANT_DESCRIPTOR_STRIDE,
	TREE_LOD_COUNT,
};
use crate::plugin::{ExtractedTreeField, TreeFieldPresenter};
use crate::select::TreeSelector;
use crate::shaders::{
	FINALIZE_SHADER, FOLIAGE_SHADER, SELECT_FOLIAGE_SHADER, SELECT_WOOD_SHADER, WOOD_SHADER,
};
use crate::template::{LeafTemplate, WoodTemplate};

use crate::SELECT_WORKGROUP;

pub struct TreeGpuPlugin;

impl Plugin for TreeGpuPlugin {
	fn build(&self, app: &mut App) {
		if !app.is_plugin_added::<ShadowReceiverPlugin>() {
			app.add_plugins(ShadowReceiverPlugin);
		}
		let Some(render_app) = app.get_sub_app_mut(RenderApp) else {
			return;
		};
		if world_surface::tree_depth() {
			prepass::install(render_app);
		}
		render_app
			.init_resource::<PendingTreeQueues>()
			.init_resource::<TreeGpuState>()
			.insert_resource(TreeGroveCatalog::render())
			.init_resource::<GroveEncodeStats>()
			.add_render_command::<Opaque3d, DrawTreeWood>()
			.add_render_command::<Opaque3d, DrawTreeFoliage>()
			.add_render_command::<bevy::pbr::Shadow, shadows::DrawTreeWoodShadow>()
			.add_render_command::<bevy::pbr::Shadow, shadows::DrawTreeFoliageShadow>()
			.add_systems(
				RenderStartup,
				(
					detect_capability,
					(init_tree_pipelines, init_templates).run_if(tree_backend_available),
				)
					.chain(),
			)
			.add_systems(
				Render,
				(
					prepare_tree_buffers.in_set(RenderSystems::PrepareResources),
					queue_tree.in_set(RenderSystems::Queue),
					shadows::queue_shadows.in_set(RenderSystems::Queue),
				),
			)
			.add_systems(RenderGraph, tree_compute.before(camera_driver));
	}
}

#[derive(Default, Deref, DerefMut, Resource)]
struct PendingTreeQueues(PendingQueues);

/// Device requirements for the resident world catalog.
pub fn supports_world_tree_field(adapter: &RenderAdapter, device: &RenderDevice) -> bool {
	let flags = adapter.get_downlevel_capabilities().flags;
	let limits = device.limits();
	let leaf_count = crate::OWNER_DESCRIPTOR_CAPACITY;
	// The leaf descriptor buffer is larger than the plant/branch buffers and a compact list.
	let largest_buffer = u64::from(leaf_count) * LEAF_DESCRIPTOR_STRIDE;
	flags.contains(
		DownlevelFlags::VERTEX_STORAGE
			| DownlevelFlags::INDIRECT_EXECUTION
			| DownlevelFlags::COMPUTE_SHADERS,
	) && limits.max_storage_buffers_per_shader_stage >= 8
		&& limits.max_storage_buffer_binding_size >= largest_buffer
		&& limits.max_buffer_size >= largest_buffer
		&& {
			let dispatch = select_dispatch_size(
				leaf_count,
				SELECT_WORKGROUP,
				limits.max_compute_workgroups_per_dimension,
			);
			dispatch.x <= limits.max_compute_workgroups_per_dimension
				&& dispatch.y <= limits.max_compute_workgroups_per_dimension
		} && limits.max_compute_workgroup_size_x >= SELECT_WORKGROUP
		&& limits.max_compute_invocations_per_workgroup >= SELECT_WORKGROUP
}

pub fn requested_world_tree_mode() -> Option<GrassGpuMode> {
	vegetation_grass_field::requested_vegetation_gpu_mode()
}

fn detect_capability(
	mut commands: Commands,
	readiness: Res<crate::backend::TreeGpuReadiness>,
	adapter: Res<RenderAdapter>,
	device: Res<RenderDevice>,
) {
	let mut capability = GrassGpuCapability::detect(&adapter);
	// The normal native world uses GPU fields too. Never admit geometry on
	// a backend lacking the storage or indirect limits required to draw it.
	let mode = requested_world_tree_mode().unwrap_or(GrassGpuMode::GpuDriven);
	capability.mode =
		if supports_world_tree_field(&adapter, &device) { mode } else { GrassGpuMode::Unsupported };
	info!(target: "maybraid.tree_field", ?mode, actual = ?capability.mode, "render backend selection");
	readiness.configure(
		device.limits().max_storage_buffer_binding_size,
		device.limits().max_buffer_size,
	);
	readiness.report(capability.submits());
	commands.insert_resource(capability);
}

fn tree_backend_available(capability: Res<GrassGpuCapability>) -> bool {
	capability.submits()
}

#[derive(Resource)]
struct TreePipelines {
	early: HashMap<CachedRenderPipelineId, CachedRenderPipelineId>,
	// Camera color pipeline -> matching coverage pipeline. Retained across
	// frames and shared by views with the same target format.
	coverage: HashMap<CachedRenderPipelineId, CachedRenderPipelineId>,
	crowns: HashMap<CachedRenderPipelineId, [CachedRenderPipelineId; 3]>,
	paint: paint::Paint,
	select_wood_layout: BindGroupLayoutDescriptor,
	select_foliage_layout: BindGroupLayoutDescriptor,
	finalize_layout: BindGroupLayoutDescriptor,
	wood_draw_layout: BindGroupLayoutDescriptor,
	foliage_draw_layout: BindGroupLayoutDescriptor,
	select_wood: CachedComputePipelineId,
	select_foliage: CachedComputePipelineId,
	finalize: CachedComputePipelineId,
	wood_variants: Variants<RenderPipeline, TreeDrawSpecializer>,
	foliage_variants: Variants<RenderPipeline, TreeDrawSpecializer>,
	wood_shadow: CachedRenderPipelineId,
	wood_proxy: CachedRenderPipelineId,
	foliage_proxy: CachedRenderPipelineId,
	foliage_shadow: CachedRenderPipelineId,
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, SpecializerKey)]
struct TreeDrawKey {
	msaa: u32,
	format: TextureFormat,
	alpha_to_coverage: bool,
	stage: paint::Stage,
}

struct TreeDrawSpecializer;

impl Specializer<RenderPipeline> for TreeDrawSpecializer {
	type Key = TreeDrawKey;

	fn specialize(
		&self,
		key: Self::Key,
		descriptor: &mut RenderPipelineDescriptor,
	) -> Result<Canonical<Self::Key>, BevyError> {
		key.stage.configure(descriptor);
		descriptor.multisample.count = key.msaa;
		descriptor.multisample.alpha_to_coverage_enabled = key.alpha_to_coverage && key.msaa > 1;
		if let Some(fragment) = descriptor.fragment.as_mut() {
			world_surface::specialize(&mut fragment.shader_defs);
			fragment.shader_defs.push(bevy::shader::ShaderDefVal::Bool(
				"TREE_HDR".into(),
				key.format == TextureFormat::Rgba16Float,
			));
			if let Some(Some(target)) = fragment.targets.first_mut() {
				target.format = key.format;
			}
		}
		Ok(key)
	}
}

fn vertex_layout() -> VertexBufferLayout {
	VertexBufferLayout {
		array_stride: WoodTemplate::VERTEX_STRIDE,
		step_mode: VertexStepMode::Vertex,
		attributes: vec![VertexAttribute {
			format: VertexFormat::Float32x2,
			offset: 0,
			shader_location: 0,
		}],
	}
}

fn init_tree_pipelines(
	device: Res<RenderDevice>,
	queue: Res<RenderQueue>,
	shadow_layout: Res<ShadowReceiverLayout>,
	mut commands: Commands,
	asset_server: Res<AssetServer>,
	pipeline_cache: Res<PipelineCache>,
) {
	let select_wood_layout = BindGroupLayoutDescriptor::new(
		"tree_select_wood_layout",
		&BindGroupLayoutEntries::sequential(
			ShaderStages::COMPUTE,
			(
				uniform_buffer::<GrassViewUniform>(false),
				storage_buffer_read_only_sized(false, None),
				storage_buffer_read_only_sized(false, None),
				storage_buffer_sized(false, None),
				storage_buffer_sized(false, None),
				storage_buffer_sized(false, None),
				storage_buffer_sized(false, None),
				storage_buffer_read_only_sized(false, None),
			),
		),
	);
	let select_foliage_layout = BindGroupLayoutDescriptor::new(
		"tree_select_foliage_layout",
		&BindGroupLayoutEntries::sequential(
			ShaderStages::COMPUTE,
			(
				uniform_buffer::<GrassViewUniform>(false),
				storage_buffer_read_only_sized(false, None),
				storage_buffer_read_only_sized(false, None),
				storage_buffer_read_only_sized(false, None),
				storage_buffer_sized(false, None),
				storage_buffer_sized(false, None),
				storage_buffer_sized(false, None),
				storage_buffer_sized(false, None),
				storage_buffer_read_only_sized(false, None),
			),
		),
	);
	let finalize_layout = BindGroupLayoutDescriptor::new(
		"tree_finalize_layout",
		&BindGroupLayoutEntries::sequential(
			ShaderStages::COMPUTE,
			(
				uniform_buffer::<GrassViewUniform>(false),
				storage_buffer_sized(false, None),
				storage_buffer_sized(false, None),
			),
		),
	);
	let wood_draw_layout = BindGroupLayoutDescriptor::new(
		"tree_wood_draw_layout",
		&BindGroupLayoutEntries::sequential(
			ShaderStages::VERTEX | ShaderStages::FRAGMENT,
			(
				uniform_buffer::<GrassViewUniform>(false),
				storage_buffer_read_only_sized(false, None),
				storage_buffer_read_only_sized(false, None),
				storage_buffer_read_only_sized(false, None),
				uniform_buffer::<GrassDrawParams>(false),
			),
		),
	);
	use bevy::render::render_resource::{
		binding_types::{sampler, texture_2d, texture_3d},
		SamplerBindingType, TextureSampleType,
	};
	let filterable = TextureSampleType::Float { filterable: true };
	let foliage_draw_layout = BindGroupLayoutDescriptor::new(
		"tree_foliage_draw_layout",
		&BindGroupLayoutEntries::sequential(
			ShaderStages::VERTEX | ShaderStages::FRAGMENT,
			(
				uniform_buffer::<GrassViewUniform>(false),
				storage_buffer_read_only_sized(false, None),
				storage_buffer_read_only_sized(false, None),
				storage_buffer_read_only_sized(false, None),
				storage_buffer_read_only_sized(false, None),
				uniform_buffer::<GrassDrawParams>(false),
				texture_2d(filterable),
				texture_3d(filterable),
				sampler(SamplerBindingType::Filtering),
				texture_2d(filterable),
			),
		),
	);

	let select_wood = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
		label: Some("tree_select_wood".into()),
		layout: vec![select_wood_layout.clone()],
		shader: asset_server.load(SELECT_WOOD_SHADER),
		shader_defs: vec![bevy::shader::ShaderDefVal::Bool(
			"TREE_CLUSTER_CULL".into(),
			crate::select::cluster_culling(),
		)],
		entry_point: Some(Cow::from("select")),
		..default()
	});
	let select_foliage = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
		label: Some("tree_select_foliage".into()),
		layout: vec![select_foliage_layout.clone()],
		shader: asset_server.load(SELECT_FOLIAGE_SHADER),
		shader_defs: vec![bevy::shader::ShaderDefVal::Bool(
			"TREE_CLUSTER_CULL".into(),
			crate::select::cluster_culling(),
		)],
		entry_point: Some(Cow::from("select")),
		..default()
	});
	let finalize = pipeline_cache.queue_compute_pipeline(ComputePipelineDescriptor {
		label: Some("tree_finalize".into()),
		layout: vec![finalize_layout.clone()],
		shader: asset_server.load(FINALIZE_SHADER),
		entry_point: Some(Cow::from("finalize")),
		..default()
	});

	let wood_shader = asset_server.load(WOOD_SHADER);
	let foliage_shader = asset_server.load(FOLIAGE_SHADER);
	let wood_descriptor = opaque_descriptor(
		"tree_wood",
		wood_shader,
		vec![wood_draw_layout.clone(), shadow_layout.0.clone()],
	);
	let foliage_descriptor = foliage_pipeline_descriptor(
		"tree_foliage",
		foliage_shader,
		vec![foliage_draw_layout.clone(), shadow_layout.0.clone()],
	);
	let wood_proxy = pipeline_cache
		.queue_render_pipeline(shadows::proxy_pipeline(wood_descriptor.clone(), false));
	let foliage_proxy = pipeline_cache
		.queue_render_pipeline(shadows::proxy_pipeline(foliage_descriptor.clone(), true));
	let wood_shadow = pipeline_cache
		.queue_render_pipeline(shadows::depth_pipeline(wood_descriptor.clone(), false));
	let foliage_shadow = pipeline_cache
		.queue_render_pipeline(shadows::depth_pipeline(foliage_descriptor.clone(), true));

	commands.insert_resource(TreePipelines {
		early: HashMap::new(),
		coverage: HashMap::new(),
		crowns: HashMap::new(),
		paint: paint::Paint::new(&device, &queue),
		wood_proxy,
		foliage_proxy,
		wood_shadow,
		foliage_shadow,
		select_wood_layout,
		select_foliage_layout,
		finalize_layout,
		wood_draw_layout,
		foliage_draw_layout,
		select_wood,
		select_foliage,
		finalize,
		wood_variants: Variants::new(TreeDrawSpecializer, wood_descriptor),
		foliage_variants: Variants::new(TreeDrawSpecializer, foliage_descriptor),
	});
}

fn opaque_descriptor(
	label: &'static str,
	shader: Handle<Shader>,
	layout: Vec<BindGroupLayoutDescriptor>,
) -> RenderPipelineDescriptor {
	RenderPipelineDescriptor {
		label: Some(label.into()),
		layout,
		vertex: VertexState { shader: shader.clone(), buffers: vec![vertex_layout()], ..default() },
		fragment: Some(FragmentState {
			shader,
			entry_point: Some("fragment".into()),
			targets: vec![Some(ColorTargetState {
				format: TextureFormat::Rgba8UnormSrgb,
				blend: None,
				write_mask: ColorWrites::ALL,
			})],
			..default()
		}),
		primitive: PrimitiveState { cull_mode: None, ..default() },
		depth_stencil: Some(DepthStencilState {
			format: CORE_3D_DEPTH_FORMAT,
			depth_write_enabled: Some(true),
			depth_compare: Some(CompareFunction::GreaterEqual),
			stencil: default(),
			bias: default(),
		}),
		..default()
	}
}

fn foliage_pipeline_descriptor(
	label: &'static str,
	shader: Handle<Shader>,
	layout: Vec<BindGroupLayoutDescriptor>,
) -> RenderPipelineDescriptor {
	let mut descriptor = opaque_descriptor(label, shader, layout);
	descriptor.vertex.entry_point = Some("vertex".into());
	descriptor.multisample = MultisampleState { alpha_to_coverage_enabled: true, ..default() };
	descriptor
}

#[derive(Resource)]
struct TreeTemplates {
	proxy: GpuTemplate,
	wood: [GpuTemplate; TREE_LOD_COUNT],
	leaf: [GpuTemplate; TREE_LOD_COUNT],
	crowns: Option<[Buffer; TREE_LOD_COUNT]>,
}

struct GpuTemplate {
	vertices: Buffer,
	indices: Buffer,
	index_count: u32,
}

fn init_templates(mut commands: Commands, device: Res<RenderDevice>) {
	let lods = [WoodLod::Near, WoodLod::Mid, WoodLod::Far];
	let wood = lods.map(|lod| {
		gpu_template(
			&device,
			&WoodTemplate::for_lod(lod).vertex_bytes(),
			&WoodTemplate::for_lod(lod).index_bytes(),
			WoodTemplate::for_lod(lod).indices.len() as u32,
			"tree_wood_template",
		)
	});
	let leaf = lods.map(|lod| {
		let template = LeafTemplate::for_lod(lod);
		gpu_template(
			&device,
			&template.draw_vertices(Partition::requested(1) == Partition::Fronds),
			&template.index_bytes(),
			template.index_count(),
			"tree_leaf_template",
		)
	});
	// One indexed light-facing quad, shared by stems and crown envelopes.
	let corners = [-1.0_f32, -1.0, 1.0, -1.0, -1.0, 1.0, 1.0, 1.0];
	let indices = [0_u32, 1, 2, 2, 1, 3];
	let proxy = gpu_template(
		&device,
		&corners.into_iter().flat_map(f32::to_le_bytes).collect::<Vec<_>>(),
		&indices.into_iter().flat_map(u32::to_le_bytes).collect::<Vec<_>>(),
		indices.len() as u32,
		"tree_shadow_quad",
	);
	let crowns = (Partition::requested(1) != Partition::None).then(|| {
		std::array::from_fn(|lod| {
			device.create_buffer_with_data(&BufferInitDescriptor {
				label: Some("tree_crown_indices"),
				contents: &crown::indices(lod as u32)
					.into_iter()
					.flat_map(u32::to_le_bytes)
					.collect::<Vec<_>>(),
				usage: BufferUsages::INDEX,
			})
		})
	});
	commands.insert_resource(TreeTemplates { wood, leaf, proxy, crowns });
}

fn gpu_template(
	device: &RenderDevice,
	vertices: &[u8],
	indices: &[u8],
	index_count: u32,
	label: &'static str,
) -> GpuTemplate {
	GpuTemplate {
		vertices: device.create_buffer_with_data(&BufferInitDescriptor {
			label: Some(label),
			contents: vertices,
			usage: BufferUsages::VERTEX,
		}),
		indices: device.create_buffer_with_data(&BufferInitDescriptor {
			label: Some(label),
			contents: indices,
			usage: BufferUsages::INDEX,
		}),
		index_count,
	}
}

#[derive(Resource, Default)]
struct TreeGpuState {
	draw_reported: [OnceLock<()>; 2],
	compute_reported: OnceLock<()>,
	active_views: HashSet<RetainedViewEntity>,
	plants: Option<Buffer>,
	branches: Option<Buffer>,
	leaves: Option<Buffer>,
	generation: u64,
	plant_count: usize,
	branch_count: usize,
	leaf_count: usize,
	pending_copies: Vec<PendingBufferCopy>,
	pending_writes: Vec<PendingBufferWrite>,
	pose_stage: Option<Buffer>,
	pending_pose_slots: Vec<u32>,
	views: HashMap<RetainedViewEntity, ViewWork>,
}

/// Keep invalidation pending until list selection has actually been encoded.
/// Pipeline compilation can defer submission across otherwise clean frames.
#[derive(Default)]
struct TreeSelectionState {
	pending: bool,
	submissions: u64,
	camera: Option<(Vec3, Mat4, f32)>,
	cascade: Option<(Mat4, f32)>,
}

impl TreeSelectionState {
	fn invalidate(&mut self, changed: bool) {
		self.pending |= changed;
	}
	// Cache the projection used for compaction, not the most recent frame.
	// Only XY translation can drift inside the shader's 1/8 guard band.
	fn observe_cascade(&mut self, clip: Mat4, wind: f32) {
		if self.cascade.is_some_and(|(old, strength)| {
			let delta = (old.w_axis - clip.w_axis).abs();
			old.x_axis == clip.x_axis
				&& old.y_axis == clip.y_axis
				&& old.z_axis == clip.z_axis
				&& delta.x.max(delta.y) <= 0.125
				&& wind.abs() <= strength
		}) {
			return;
		}
		self.pending = true;
		self.cascade = Some((clip, wind.abs()));
	}
	fn observe_camera(&mut self, position: Vec3, clip: Mat4, wind: f32) {
		let key = if crate::select::cluster_culling() {
			(position, clip, wind.abs())
		} else {
			(position, Mat4::IDENTITY, 0.)
		};
		self.pending |= self.camera != Some(key);
		self.camera = Some(key);
	}
	fn submitted(&mut self) {
		self.pending = false;
		self.submissions += 1;
	}
}

/// Exact inputs of CPU span selection. Wind time and lighting are draw-only.
/// Catalog generations cover descriptor replacements. A pose can also move
/// bounds without changing generation, so pose uploads bypass reuse.
#[derive(Clone, Copy, PartialEq)]
struct CullKey {
	generation: u64,
	clip: Mat4,
	camera: Vec3,
	resolution: Vec4,
	thresholds: LodThresholds,
	wind: f32,
}

impl CullKey {
	fn from_view(generation: u64, view: &GrassViewUniform, thresholds: LodThresholds) -> Self {
		Self {
			generation,
			clip: view.clip_from_world,
			camera: view.world_position.truncate(),
			resolution: view.resolution,
			thresholds,
			wind: view.wind.w.abs(),
		}
	}
}

struct ViewWork {
	early_leaves: std::sync::atomic::AtomicBool,
	cull_key: Option<CullKey>,
	pass: TreePass,
	partition: Partition,
	view_uniform: Buffer,
	counters: Buffer,
	wood_lists: [Buffer; TREE_LOD_COUNT],
	foliage_lists: [Buffer; TREE_LOD_COUNT],
	indirect: Buffer,
	#[allow(dead_code)]
	wood_params: [Buffer; TREE_LOD_COUNT],
	#[allow(dead_code)]
	foliage_params: [Buffer; TREE_LOD_COUNT],
	select_wood_bg: BindGroup,
	select_foliage_bg: BindGroup,
	finalize_bg: BindGroup,
	wood_draw_bgs: [BindGroup; TREE_LOD_COUNT],
	foliage_draw_bgs: [BindGroup; TREE_LOD_COUNT],
	cpu_wood_counts: [u32; TREE_LOD_COUNT],
	cpu_foliage_counts: [u32; TREE_LOD_COUNT],
	span_buffer: Buffer,
	selection: TreeSelectionState,
	retained: RetainedGroveFrame,
	last_bands: HashMap<GroveId, u32>,
	visible_branches: u32,
	visible_leaves: u32,
	span_count: u32,
	list_capacity: u32,
}

impl TreeGpuState {
	/// A single queue upload for all changed plants in a frame. Scatter the
	/// contiguous staging data after descriptor admission and arena growth.
	fn stage_poses(
		&mut self,
		device: &RenderDevice,
		queue: &RenderQueue,
		catalog: &TreeGroveCatalog,
	) -> u64 {
		let size = catalog.pose_upload_bytes();
		if size == 0 {
			return 0;
		}
		if self.pose_stage.as_ref().is_none_or(|buffer| buffer.size() < size) {
			self.pose_stage = Some(device.create_buffer(&BufferDescriptor {
				label: Some("tree_pose_stage"),
				size: size.next_power_of_two(),
				usage: BufferUsages::COPY_SRC | BufferUsages::COPY_DST,
				mapped_at_creation: false,
			}));
		}
		let mut bytes = Vec::with_capacity(size as usize);
		for update in &catalog.pose_uploads {
			self.pending_pose_slots.push(update.slot);
			bytes.extend_from_slice(&update.pose.bytes());
		}
		if let Some(stage) = &self.pose_stage {
			queue.write_buffer(stage, 0, &bytes);
		}
		size
	}

	fn buffer_snapshot(&self, grove_residency: bool) -> TreeGpuSnapshot {
		let mut views: Vec<_> = self
			.views
			.iter()
			.map(|(id, work)| {
				let mut snapshot = TreeViewBufferStats {
					view: format!("{id:?}"),
					subview_index: id.subview_index,
					is_shadow: work.pass != TreePass::Camera,
					selection_pending: work.selection.pending,
					selection_submissions: work.selection.submissions,
					wood_lists_bytes: work.wood_lists.iter().map(|buffer| buffer.size()).sum(),
					foliage_lists_bytes: work
						.foliage_lists
						.iter()
						.map(|buffer| buffer.size())
						.sum(),
					visible_spans_bytes: work.span_buffer.size(),
					counters_bytes: work.counters.size(),
					indirect_bytes: work.indirect.size(),
					uniforms_bytes: work.view_uniform.size()
						+ work.wood_params.iter().map(|buffer| buffer.size()).sum::<u64>()
						+ work.foliage_params.iter().map(|buffer| buffer.size()).sum::<u64>(),
					..Default::default()
				};
				for grove in &work.retained.groves {
					let lod = grove.lod as usize;
					if lod < TREE_LOD_COUNT {
						snapshot.grove_count_by_lod[lod] += 1;
						snapshot.branch_candidates_by_lod[lod] += grove.span.branch_count as u64;
						snapshot.leaf_candidates_by_lod[lod] += grove.span.leaf_count as u64;
					}
				}
				snapshot
			})
			.collect();
		views.sort_by(|a, b| a.view.cmp(&b.view));
		TreeGpuSnapshot {
			grove_residency,
			generation: self.generation,
			plants_bytes: self.plants.as_ref().map_or(0, |buffer| buffer.size()),
			branches_bytes: self.branches.as_ref().map_or(0, |buffer| buffer.size()),
			leaves_bytes: self.leaves.as_ref().map_or(0, |buffer| buffer.size()),
			views,
			..Default::default()
		}
	}
}

fn prepare_tree_buffers(
	extracted: Option<Res<ExtractedTreeField>>,
	mut ops: ResMut<TreeCatalogOps>,
	mut poses: ResMut<crate::TreePoses>,
	mut catalog: ResMut<TreeGroveCatalog>,
	capability: Option<Res<GrassGpuCapability>>,
	pipelines: Option<Res<TreePipelines>>,
	pipeline_cache: Res<PipelineCache>,
	device: Res<RenderDevice>,
	queue: Res<RenderQueue>,
	views: Query<(&ExtractedView, Has<Camera3d>, Option<&bevy::pbr::LightEntity>, Option<&Msaa>)>,
	mut stats: Option<ResMut<TreeFieldStats>>,
	diagnostics: Option<Res<TreeGpuDiagnostics>>,
	mut encode: ResMut<GroveEncodeStats>,
	mut state: ResMut<TreeGpuState>,
	policy: Option<Res<GroveRetainPolicy>>,
) {
	let (Some(extracted), Some(pipelines), Some(capability)) = (extracted, pipelines, capability)
	else {
		return;
	};
	if !capability.submits() {
		return;
	}
	let CatalogApply { leftover, .. } = catalog.apply(ops.take(), crate::ADMISSION_BUDGET);
	ops.ops.extend(leftover);
	catalog.apply_poses(&mut poses, Some(&ops.ops), extracted.settings.wind.strength_m);
	encode.catalog_writes = catalog.last_writes;
	encode.catalog_bytes = catalog.last_write_bytes;
	encode.catalog_clones = catalog.clones;
	encode.truncated_plants = catalog.truncated_plants;
	encode.passes = 0;
	encode.dispatches = 0;
	encode.draws = 0;
	encode.uniform_writes = 0;
	encode.span_uploads = 0;
	encode.retained_clean = 0;

	let diagnostics = diagnostics.filter(|_| extracted.settings.diagnostics);
	let mut upload = None;
	let mut grew = false;
	if catalog.last_writes > 0 {
		let started = diagnostics.as_ref().map(|_| std::time::Instant::now());
		let (buffers_grew, bytes) = upload_catalog(&device, state.as_mut(), &catalog);
		grew = buffers_grew;
		upload = started.map(|start| (bytes, start.elapsed().as_secs_f64() * 1000.0));
	}
	let pose_bytes = state.stage_poses(&device, &queue, &catalog);
	if extracted.settings.diagnostics {
		if let Some(stats) = stats.as_deref_mut() {
			*stats = TreeFieldStats::default();
			stats.plants_resident = catalog.resident_plants() as u32;
			stats.branches_resident = catalog.resident_branches() as u32;
			stats.leaves_resident = catalog.resident_leaves() as u32;
			stats.generation = catalog.generation;
		}
	}
	if catalog.is_empty() {
		state.views.clear();
		state.active_views.clear();
		state.plants = None;
		state.branches = None;
		state.leaves = None;
		state.pending_copies.clear();
		state.pending_writes.clear();
		state.pose_stage = None;
		state.pending_pose_slots.clear();
		if let Some(diagnostics) = &diagnostics {
			diagnostics.publish(
				state.buffer_snapshot(extracted.grove_residency),
				upload,
				pose_bytes,
			);
		}
		return;
	}
	let (Some(plants), Some(branches), Some(leaves)) =
		(state.plants.clone(), state.branches.clone(), state.leaves.clone())
	else {
		return;
	};
	let force_rebuild = policy.map(|policy| policy.forces_rebuild()).unwrap_or(false);
	// Only these views have a matching render phase. Point/spot lights and
	// UI cameras otherwise allocate and compact additional copies of the grove.
	let submitted_views = || {
		views.iter().filter_map(|(view, camera, light, msaa)| {
			let partition = Partition::camera(
				msaa.map_or(0, |m| m.samples()),
				camera && capability.mode == GrassGpuMode::GpuDriven,
			);
			let sun = matches!(light, Some(bevy::pbr::LightEntity::Directional { .. }));
			(camera || (sun && extracted.shadow_mode != CanopyShadowMode::Off))
				.then_some((view, partition))
		})
	};
	let mut live = HashSet::new();
	for (view, _) in submitted_views() {
		let retained = view.retained_view_entity;
		live.insert(retained);
		state.views.entry(retained).or_insert_with(|| {
			create_view_work(
				&device,
				&queue,
				&pipeline_cache,
				&pipelines,
				&plants,
				&branches,
				&leaves,
				view,
				&extracted,
				&catalog,
			)
		});
	}
	state.views.retain(|key, _| live.contains(key));
	state.active_views = live;

	let mut pending_copies = std::mem::take(&mut state.pending_copies);
	for (view, partition) in submitted_views() {
		let Some(work) = state.views.get_mut(&view.retained_view_entity) else {
			continue;
		};
		work.selection.invalidate(work.partition != partition);
		work.partition = partition;
		let (span_grew, list_grew) = refresh_tree_view(
			&device,
			&queue,
			view,
			&extracted,
			&catalog,
			work,
			&mut encode,
			force_rebuild,
			&mut pending_copies,
		);
		if grew || span_grew || list_grew {
			rebind_tree_select(
				&device,
				&pipeline_cache,
				&pipelines,
				&plants,
				&branches,
				&leaves,
				work,
			);
		}
	}
	state.pending_copies = pending_copies;

	if capability.mode == GrassGpuMode::CpuSelect {
		cpu_fill_lists(
			&device,
			state.as_mut(),
			&extracted,
			&catalog,
			submitted_views().map(|(view, _)| view),
			stats.as_deref_mut(),
		);
	} else if extracted.settings.diagnostics && stats.is_some() {
		record_cpu_stats(
			&extracted,
			&catalog,
			submitted_views()
				.map(|(view, _)| view)
				.filter(|view| view.target_format != CORE_3D_SHADOW_MAP_FORMAT),
			stats.as_deref_mut(),
		);
	}
	if let Some(diagnostics) = &diagnostics {
		diagnostics.publish(state.buffer_snapshot(extracted.grove_residency), upload, pose_bytes);
	}
}

fn upload_catalog(
	device: &RenderDevice,
	state: &mut TreeGpuState,
	catalog: &TreeGroveCatalog,
) -> (bool, u64) {
	let plant_bytes =
		(catalog.plant_slots() as u64 * PLANT_DESCRIPTOR_STRIDE).max(PLANT_DESCRIPTOR_STRIDE);
	let branch_bytes =
		(catalog.branch_slots() as u64 * BRANCH_DESCRIPTOR_STRIDE).max(BRANCH_DESCRIPTOR_STRIDE);
	let leaf_bytes =
		(catalog.leaf_slots() as u64 * LEAF_DESCRIPTOR_STRIDE).max(LEAF_DESCRIPTOR_STRIDE);
	let grew = grow_storage_buffer(
		device,
		&mut state.plants,
		plant_bytes,
		PLANT_DESCRIPTOR_STRIDE,
		"tree_plants",
		&mut state.pending_copies,
	) | grow_storage_buffer(
		device,
		&mut state.branches,
		branch_bytes,
		BRANCH_DESCRIPTOR_STRIDE,
		"tree_branches",
		&mut state.pending_copies,
	) | grow_storage_buffer(
		device,
		&mut state.leaves,
		leaf_bytes,
		LEAF_DESCRIPTOR_STRIDE,
		"tree_leaves",
		&mut state.pending_copies,
	);
	let mut upload_bytes = 0;
	for upload in &catalog.last_uploads {
		upload_bytes += write_encoded_span(
			device,
			state.plants.as_ref(),
			upload.plants,
			PLANT_DESCRIPTOR_STRIDE,
			&catalog.encode_plants(upload),
			&mut state.pending_writes,
		);
		upload_bytes += write_encoded_span(
			device,
			state.branches.as_ref(),
			upload.branches,
			BRANCH_DESCRIPTOR_STRIDE,
			&catalog.encode_branches(upload),
			&mut state.pending_writes,
		);
		upload_bytes += write_encoded_span(
			device,
			state.leaves.as_ref(),
			upload.leaves,
			LEAF_DESCRIPTOR_STRIDE,
			&catalog.encode_leaves(upload),
			&mut state.pending_writes,
		);
	}
	state.generation = catalog.generation;
	state.plant_count = catalog.plant_slots();
	state.branch_count = catalog.branch_slots();
	state.leaf_count = catalog.leaf_slots();
	state.draw_reported = Default::default();
	state.compute_reported = OnceLock::new();
	(grew, upload_bytes)
}

fn write_encoded_span(
	device: &RenderDevice,
	buffer: Option<&Buffer>,
	span: vegetation_grass_field::RangeSpan,
	stride: u64,
	bytes: &[u8],
	pending: &mut Vec<PendingBufferWrite>,
) -> u64 {
	if span.is_empty() || bytes.is_empty() {
		return 0;
	}
	let Some(buffer) = buffer else {
		return 0;
	};
	stage_buffer_write(device, buffer, span.offset as u64 * stride, bytes, pending);
	bytes.len() as u64
}

fn make_view_uniform(
	view: &ExtractedView,
	extracted: &ExtractedTreeField,
	catalog: &TreeGroveCatalog,
	capacity: u32,
	work_branches: u32,
	work_leaves: u32,
	span_count: u32,
) -> GrassViewUniform {
	let world_from_view = view.world_from_view.to_matrix();
	let view_from_world = world_from_view.inverse();
	let clip_from_world = view.clip_from_world.unwrap_or(view.clip_from_view * view_from_world);
	let world_from_clip = clip_from_world.inverse();
	let kind = TreePass::for_view(view, extracted.shadow_mode);
	let thresholds = if view.target_format == CORE_3D_SHADOW_MAP_FORMAT {
		// A directional light camera has no useful world-space distance for
		// plant LOD. Grove spans carry cascade LOD; isolated patches retain
		// near geometry after light-frustum culling, regardless of light origin.
		LodThresholds {
			near_m: f32::MAX,
			mid_m: f32::MAX,
			card_m: f32::MAX,
			near_density: 1.0,
			mid_density: 1.0,
			card_density: 1.0,
			min_height_px: 0.0,
		}
	} else {
		extracted.selection_lod()
	};
	GrassViewUniform {
		clip_from_world,
		world_from_clip,
		world_position: view.world_from_view.translation().extend(extracted.time_s),
		prev_world_position: view.world_from_view.translation().extend(extracted.prev_time_s),
		resolution: Vec4::new(
			view.viewport.z as f32,
			view.viewport.w as f32,
			fov_y(&view.clip_from_view),
			kind as u32 as f32,
		),
		wind: Vec4::new(
			extracted.settings.wind.direction_xz.x,
			extracted.settings.wind.direction_xz.y,
			extracted.settings.wind.speed,
			extracted.settings.wind.strength_m,
		),
		lod_distances: Vec4::new(
			extracted.settings.wind.speed,
			thresholds.near_m,
			thresholds.mid_m,
			thresholds.card_m,
		),
		lod_density: Vec4::new(
			thresholds.near_density,
			thresholds.mid_density,
			thresholds.card_density,
			thresholds.min_height_px,
		),
		counts: Vec4::new(
			work_branches as f32,
			capacity as f32,
			work_leaves as f32,
			catalog.plant_slots() as f32,
		),
		light_direction: extracted.light_direction.extend(span_count as f32),
	}
}

fn fov_y(clip_from_view: &Mat4) -> f32 {
	let f = clip_from_view.y_axis.y.abs().max(1e-5);
	2.0 * (1.0 / f).atan()
}

fn create_view_work(
	device: &RenderDevice,
	_queue: &RenderQueue,
	pipeline_cache: &PipelineCache,
	pipelines: &TreePipelines,
	plants: &Buffer,
	branches: &Buffer,
	leaves: &Buffer,
	view: &ExtractedView,
	extracted: &ExtractedTreeField,
	_catalog: &TreeGroveCatalog,
) -> ViewWork {
	let view_uniform = device.create_buffer(&BufferDescriptor {
		label: Some("tree_view_uniform"),
		size: 256,
		usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
		mapped_at_creation: false,
	});
	let counters = device.create_buffer(&BufferDescriptor {
		label: Some("tree_counters"),
		size: 72,
		usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
		mapped_at_creation: false,
	});
	let list_size = u64::from(INITIAL_LIST_ITEMS) * 4;
	let wood_lists = [0, 1, 2].map(|_| {
		device.create_buffer(&BufferDescriptor {
			label: Some("tree_wood_list"),
			size: list_size,
			usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
			mapped_at_creation: false,
		})
	});
	let foliage_lists = [0, 1, 2].map(|_| {
		device.create_buffer(&BufferDescriptor {
			label: Some("tree_foliage_list"),
			size: list_size,
			usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
			mapped_at_creation: false,
		})
	});
	let indirect = device.create_buffer(&BufferDescriptor {
		label: Some("tree_indirect"),
		size: DRAW_INDEXED_INDIRECT_STRIDE * Partition::requested(1).indirect_slots(),
		usage: BufferUsages::STORAGE
			| BufferUsages::INDIRECT
			| BufferUsages::COPY_DST
			| BufferUsages::COPY_SRC,
		mapped_at_creation: false,
	});
	let wood_params = [0u32, 1, 2].map(|lod| {
		params_buffer(
			device,
			lod,
			WoodLod::from_bucket(lod).map(|w| w.index_count()).unwrap_or(0),
			WoodLod::from_bucket(lod).map(|w| w.vertex_count()).unwrap_or(0),
		)
	});
	let foliage_params = [0u32, 1, 2].map(|lod| {
		let detail = WoodLod::from_bucket(lod).unwrap_or(WoodLod::Far);
		params_buffer(
			device,
			lod,
			LeafTemplate::index_count_for(detail),
			LeafTemplate::vertex_count_for(detail),
		)
	});
	let span_buffer = device.create_buffer(&BufferDescriptor {
		label: Some("tree_visible_spans"),
		size: GroveVisibleSpan::STRIDE * 256,
		usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
		mapped_at_creation: false,
	});

	let select_wood_bg = device.create_bind_group(
		Some("tree_select_wood_bg"),
		&pipeline_cache.get_bind_group_layout(&pipelines.select_wood_layout),
		&BindGroupEntries::sequential((
			view_uniform.as_entire_buffer_binding(),
			plants.as_entire_buffer_binding(),
			branches.as_entire_buffer_binding(),
			counters.as_entire_buffer_binding(),
			wood_lists[0].as_entire_buffer_binding(),
			wood_lists[1].as_entire_buffer_binding(),
			wood_lists[2].as_entire_buffer_binding(),
			span_buffer.as_entire_buffer_binding(),
		)),
	);
	let select_foliage_bg = device.create_bind_group(
		Some("tree_select_foliage_bg"),
		&pipeline_cache.get_bind_group_layout(&pipelines.select_foliage_layout),
		&BindGroupEntries::sequential((
			view_uniform.as_entire_buffer_binding(),
			plants.as_entire_buffer_binding(),
			branches.as_entire_buffer_binding(),
			leaves.as_entire_buffer_binding(),
			counters.as_entire_buffer_binding(),
			foliage_lists[0].as_entire_buffer_binding(),
			foliage_lists[1].as_entire_buffer_binding(),
			foliage_lists[2].as_entire_buffer_binding(),
			span_buffer.as_entire_buffer_binding(),
		)),
	);
	let finalize_bg = device.create_bind_group(
		Some("tree_finalize_bg"),
		&pipeline_cache.get_bind_group_layout(&pipelines.finalize_layout),
		&BindGroupEntries::sequential((
			view_uniform.as_entire_buffer_binding(),
			counters.as_entire_buffer_binding(),
			indirect.as_entire_buffer_binding(),
		)),
	);
	let wood_draw_bgs = [0, 1, 2].map(|lod| {
		device.create_bind_group(
			Some("tree_wood_draw_bg"),
			&pipeline_cache.get_bind_group_layout(&pipelines.wood_draw_layout),
			&BindGroupEntries::sequential((
				view_uniform.as_entire_buffer_binding(),
				plants.as_entire_buffer_binding(),
				branches.as_entire_buffer_binding(),
				wood_lists[lod].as_entire_buffer_binding(),
				wood_params[lod].as_entire_buffer_binding(),
			)),
		)
	});
	let foliage_draw_bgs = [0, 1, 2].map(|lod| {
		device.create_bind_group(
			Some("tree_foliage_draw_bg"),
			&pipeline_cache.get_bind_group_layout(&pipelines.foliage_draw_layout),
			&BindGroupEntries::sequential((
				view_uniform.as_entire_buffer_binding(),
				plants.as_entire_buffer_binding(),
				branches.as_entire_buffer_binding(),
				leaves.as_entire_buffer_binding(),
				foliage_lists[lod].as_entire_buffer_binding(),
				foliage_params[lod].as_entire_buffer_binding(),
				&pipelines.paint.plane,
				&pipelines.paint.volume,
				&pipelines.paint.sampler,
				&pipelines.paint.atlas,
			)),
		)
	});

	ViewWork {
		cull_key: None,
		pass: TreePass::for_view(view, extracted.shadow_mode),
		partition: Partition::None,
		view_uniform,
		counters,
		wood_lists,
		foliage_lists,
		indirect,
		wood_params,
		foliage_params,
		select_wood_bg,
		select_foliage_bg,
		finalize_bg,
		wood_draw_bgs,
		foliage_draw_bgs,
		cpu_wood_counts: [0; TREE_LOD_COUNT],
		cpu_foliage_counts: [0; TREE_LOD_COUNT],
		span_buffer,
		early_leaves: default(),
		selection: TreeSelectionState { pending: true, ..Default::default() },
		retained: RetainedGroveFrame::default(),
		last_bands: HashMap::new(),
		visible_branches: 0,
		visible_leaves: 0,
		span_count: 0,
		list_capacity: INITIAL_LIST_ITEMS,
	}
}

fn params_buffer(device: &RenderDevice, lod: u32, index_count: u32, vertex_count: u32) -> Buffer {
	let params = GrassDrawParams { lod_bucket: lod, index_count, vertex_count, view_kind: 0 };
	device.create_buffer_with_data(&BufferInitDescriptor {
		label: Some("tree_draw_params"),
		contents: &params.to_std140_bytes(),
		usage: BufferUsages::UNIFORM | BufferUsages::COPY_DST,
	})
}

fn write_view_uniform(queue: &RenderQueue, buffer: &Buffer, uniform: &GrassViewUniform) {
	queue.write_buffer(buffer, 0, &uniform.to_std140_bytes());
}

fn refresh_tree_view(
	device: &RenderDevice,
	queue: &RenderQueue,
	view: &ExtractedView,
	extracted: &ExtractedTreeField,
	catalog: &TreeGroveCatalog,
	work: &mut ViewWork,
	encode: &mut GroveEncodeStats,
	force_rebuild: bool,
	pending_copies: &mut Vec<PendingBufferCopy>,
) -> (bool, bool) {
	let thresholds = extracted.selection_lod();
	let uniform_probe = make_view_uniform(view, extracted, catalog, work.list_capacity, 0, 0, 0);
	let key = CullKey::from_view(catalog.generation, &uniform_probe, thresholds);
	let previous = std::mem::replace(&mut work.cull_key, extracted.grove_residency.then_some(key));
	if !force_rebuild
		&& extracted.grove_residency
		&& previous == Some(key)
		&& catalog.pose_uploads.is_empty()
	{
		// The compute submission can still be pending. Keep its dirty bit,
		// spans and counts intact while refreshing animation and lighting.
		encode.uniform_writes += 1;
		encode.retained_clean += 1;
		write_tree_view(queue, work, uniform_probe);
		return (false, false);
	}
	let groves = if extracted.grove_residency && view.target_format == CORE_3D_SHADOW_MAP_FORMAT {
		shadows::visible_groves(view, &uniform_probe, catalog, extracted.settings.wind.strength_m)
	} else if extracted.grove_residency {
		cull_woody_groves(
			&uniform_probe,
			thresholds,
			catalog.live_records(),
			&|id| work.last_bands.get(&id).copied(),
			extracted.settings.wind.strength_m.abs() * 1.2,
		)
	} else {
		Vec::new()
	};
	remember_bands(&mut work.last_bands, &groves);
	let submit = GroveSubmit::plan(
		&work.retained,
		view.viewport.z,
		view.viewport.w,
		fov_y(&view.clip_from_view),
		thresholds.card_m,
		groves,
		extracted.grove_residency,
		catalog.branch_slots() as u32,
		catalog.leaf_slots() as u32,
		force_rebuild,
	);
	let _span = if submit.dirty {
		bevy::log::info_span!("grove rebuild").entered()
	} else {
		bevy::log::info_span!("grove retained (clean)").entered()
	};
	let stamped = {
		let span_buffer = &mut work.span_buffer;
		submit.stamp(&mut work.retained, encode, |groves| {
			upload_visible_spans(device, queue, span_buffer, groves, "tree_visible_spans")
		})
	};
	let pass = TreePass::for_view(view, extracted.shadow_mode);
	// Pose transitions can change compaction without changing descriptor
	// addresses. Subsequent motion only changes the grove cull and band.
	let membership_changed = catalog
		.pose_uploads
		.iter()
		.any(|update| update.reselect && work.last_bands.contains_key(&update.id));
	work.selection
		.invalidate(stamped.dirty || work.pass != pass || membership_changed);
	if work.selection.pending {
		work.selection.cascade = None;
	}
	work.pass = pass;
	if work.pass == TreePass::Camera {
		work.selection.observe_camera(key.camera, key.clip, key.wind);
	} else if matches!(pass, TreePass::DetailedCrown | TreePass::Fitted) {
		work.selection
			.observe_cascade(uniform_probe.clip_from_world, uniform_probe.wind.w);
	}
	work.visible_branches = stamped.work_branches;
	work.visible_leaves = stamped.work_leaves;
	work.span_count = stamped.span_count;
	// Reserve up to 64K spare ordinals per camera list for indexed crowns.
	// Excess crowns still draw with the original full template.
	let reserve =
		if work.partition == Partition::Fronds { stamped.work_leaves.min(65536) } else { 0 };
	let needed = stamped.work_branches.max(stamped.work_leaves.saturating_add(reserve)).max(1);
	let list_grew = grow_list_buffers(
		device,
		work.wood_lists.iter_mut().chain(work.foliage_lists.iter_mut()),
		needed,
		"tree_instance_list",
		pending_copies,
	);
	if list_grew {
		work.list_capacity = (work.wood_lists[0].size() / 4) as u32;
	}
	write_tree_view(queue, work, uniform_probe);
	(stamped.span_grew, list_grew)
}

fn write_tree_view(queue: &RenderQueue, work: &ViewWork, mut uniform: GrassViewUniform) {
	uniform.counts.x = work.visible_branches as f32;
	uniform.counts.y = work.list_capacity as f32;
	uniform.counts.z = work.visible_leaves as f32;
	uniform.light_direction.w = work.span_count as f32;
	// Negative tags are partitioned cameras, positive tags are light views.
	match work.partition {
		Partition::None => {}
		Partition::Crowns => uniform.resolution.w = -1.0,
		Partition::Fronds => uniform.resolution.w = -2.0,
	}
	write_view_uniform(queue, &work.view_uniform, &uniform);
}

fn rebind_tree_select(
	device: &RenderDevice,
	pipeline_cache: &PipelineCache,
	pipelines: &TreePipelines,
	plants: &Buffer,
	branches: &Buffer,
	leaves: &Buffer,
	work: &mut ViewWork,
) {
	work.select_wood_bg = device.create_bind_group(
		Some("tree_select_wood_bg"),
		&pipeline_cache.get_bind_group_layout(&pipelines.select_wood_layout),
		&BindGroupEntries::sequential((
			work.view_uniform.as_entire_buffer_binding(),
			plants.as_entire_buffer_binding(),
			branches.as_entire_buffer_binding(),
			work.counters.as_entire_buffer_binding(),
			work.wood_lists[0].as_entire_buffer_binding(),
			work.wood_lists[1].as_entire_buffer_binding(),
			work.wood_lists[2].as_entire_buffer_binding(),
			work.span_buffer.as_entire_buffer_binding(),
		)),
	);
	work.select_foliage_bg = device.create_bind_group(
		Some("tree_select_foliage_bg"),
		&pipeline_cache.get_bind_group_layout(&pipelines.select_foliage_layout),
		&BindGroupEntries::sequential((
			work.view_uniform.as_entire_buffer_binding(),
			plants.as_entire_buffer_binding(),
			branches.as_entire_buffer_binding(),
			leaves.as_entire_buffer_binding(),
			work.counters.as_entire_buffer_binding(),
			work.foliage_lists[0].as_entire_buffer_binding(),
			work.foliage_lists[1].as_entire_buffer_binding(),
			work.foliage_lists[2].as_entire_buffer_binding(),
			work.span_buffer.as_entire_buffer_binding(),
		)),
	);
	work.wood_draw_bgs = [0, 1, 2].map(|lod| {
		device.create_bind_group(
			Some("tree_wood_draw_bg"),
			&pipeline_cache.get_bind_group_layout(&pipelines.wood_draw_layout),
			&BindGroupEntries::sequential((
				work.view_uniform.as_entire_buffer_binding(),
				plants.as_entire_buffer_binding(),
				branches.as_entire_buffer_binding(),
				work.wood_lists[lod].as_entire_buffer_binding(),
				work.wood_params[lod].as_entire_buffer_binding(),
			)),
		)
	});
	work.foliage_draw_bgs = [0, 1, 2].map(|lod| {
		device.create_bind_group(
			Some("tree_foliage_draw_bg"),
			&pipeline_cache.get_bind_group_layout(&pipelines.foliage_draw_layout),
			&BindGroupEntries::sequential((
				work.view_uniform.as_entire_buffer_binding(),
				plants.as_entire_buffer_binding(),
				branches.as_entire_buffer_binding(),
				leaves.as_entire_buffer_binding(),
				work.foliage_lists[lod].as_entire_buffer_binding(),
				work.foliage_params[lod].as_entire_buffer_binding(),
				&pipelines.paint.plane,
				&pipelines.paint.volume,
				&pipelines.paint.sampler,
				&pipelines.paint.atlas,
			)),
		)
	});
}

fn cpu_fill_lists<'a>(
	device: &RenderDevice,
	state: &mut TreeGpuState,
	extracted: &ExtractedTreeField,
	catalog: &TreeGroveCatalog,
	views: impl Iterator<Item = &'a ExtractedView>,
	mut stats: Option<&mut TreeFieldStats>,
) {
	let mut recorded = false;
	for view in views {
		if !view_submits_tree(view, extracted.shadow_mode) {
			continue;
		}
		let Some(work) = state.views.get_mut(&view.retained_view_entity) else {
			continue;
		};
		if !work.selection.pending {
			continue;
		}
		let uniform = make_view_uniform(
			view,
			extracted,
			catalog,
			work.list_capacity,
			work.visible_branches,
			work.visible_leaves,
			work.span_count,
		);
		let selector = TreeSelector::from_view(uniform, &extracted.settings);
		let spans = work.retained.groves.iter().map(|grove| grove.span).collect::<Vec<_>>();
		let lists = if extracted.grove_residency {
			selector.compact_catalog(catalog, Some(&spans))
		} else {
			selector.compact_catalog(catalog, None)
		};
		for lod in 0..TREE_LOD_COUNT {
			if !lists.wood[lod].is_empty() {
				let bytes: Vec<u8> = lists.wood[lod].iter().flat_map(|i| i.to_le_bytes()).collect();
				stage_buffer_write(
					device,
					&work.wood_lists[lod],
					0,
					&bytes,
					&mut state.pending_writes,
				);
			}
			if !lists.foliage[lod].is_empty() {
				let bytes: Vec<u8> =
					lists.foliage[lod].iter().flat_map(|i| i.to_le_bytes()).collect();
				stage_buffer_write(
					device,
					&work.foliage_lists[lod],
					0,
					&bytes,
					&mut state.pending_writes,
				);
			}
			work.cpu_wood_counts[lod] = lists.wood[lod].len() as u32;
			work.cpu_foliage_counts[lod] = lists.foliage[lod].len() as u32;
		}
		work.selection.submitted();
		if extracted.settings.diagnostics
			&& !recorded
			&& view.retained_view_entity.subview_index == 0
		{
			record_lists(&lists, stats.as_deref_mut());
			recorded = true;
		}
	}
}

fn record_cpu_stats<'a>(
	extracted: &ExtractedTreeField,
	catalog: &TreeGroveCatalog,
	views: impl Iterator<Item = &'a ExtractedView>,
	mut stats: Option<&mut TreeFieldStats>,
) {
	for view in views {
		if view.retained_view_entity.subview_index != 0 {
			continue;
		}
		let capacity = extracted
			.settings
			.max_per_lod
			.max(catalog.branch_slots() as u32)
			.max(catalog.leaf_slots() as u32)
			.max(1);
		let uniform = make_view_uniform(
			view,
			extracted,
			catalog,
			capacity,
			catalog.branch_slots() as u32,
			catalog.leaf_slots() as u32,
			0,
		);
		let selector = TreeSelector::from_view(uniform, &extracted.settings);
		let lists = selector.compact_catalog(catalog, None);
		record_lists(&lists, stats.as_deref_mut());
		break;
	}
}

fn record_lists(lists: &crate::select::CompactedTreeLists, stats: Option<&mut TreeFieldStats>) {
	if let Some(stats) = stats {
		stats.considered_wood += lists.considered_wood;
		stats.considered_foliage += lists.considered_foliage;
		stats.submitted_wood += lists.submitted_wood;
		stats.submitted_foliage += lists.submitted_foliage;
		stats.overflow += lists
			.wood_overflow
			.iter()
			.chain(lists.foliage_overflow.iter())
			.copied()
			.sum::<u32>();
		stats.triangles += lists.triangle_count();
	}
}

fn view_submits_tree(view: &ExtractedView, shadow_mode: CanopyShadowMode) -> bool {
	view.target_format != CORE_3D_SHADOW_MAP_FORMAT || shadow_mode != CanopyShadowMode::Off
}

fn tree_compute(
	mut render_context: RenderContext,
	pipelines: Option<Res<TreePipelines>>,
	pipeline_cache: Res<PipelineCache>,
	mut state: Option<ResMut<TreeGpuState>>,
	capability: Option<Res<GrassGpuCapability>>,
	device: Res<RenderDevice>,
	mut encode: Option<ResMut<GroveEncodeStats>>,
) {
	if let Some(state) = state.as_deref_mut() {
		encode_arena_copies(
			render_context.command_encoder(),
			&mut state.pending_copies,
			&mut state.pending_writes,
		);
		if let (Some(stage), Some(plants)) = (&state.pose_stage, &state.plants) {
			let stride = PLANT_DESCRIPTOR_STRIDE - crate::layout::PLANT_POSE_OFFSET;
			for (i, slot) in state.pending_pose_slots.drain(..).enumerate() {
				let dst = slot as u64 * PLANT_DESCRIPTOR_STRIDE + crate::layout::PLANT_POSE_OFFSET;
				render_context.command_encoder().copy_buffer_to_buffer(
					stage,
					i as u64 * stride,
					plants,
					dst,
					stride,
				);
			}
		}
	}
	let Some(pipelines) = pipelines else {
		return;
	};
	let Some(state) = state.as_deref_mut() else {
		return;
	};
	let Some(capability) = capability else {
		return;
	};
	if capability.mode != GrassGpuMode::GpuDriven || state.plant_count == 0 {
		return;
	}
	match pipeline_cache.get_compute_pipeline_state(pipelines.select_wood) {
		CachedPipelineState::Ok(_) => {}
		_ => return,
	};
	let Some(select_wood) = pipeline_cache.get_compute_pipeline(pipelines.select_wood) else {
		return;
	};
	let Some(select_foliage) = pipeline_cache.get_compute_pipeline(pipelines.select_foliage) else {
		return;
	};
	let Some(finalize) = pipeline_cache.get_compute_pipeline(pipelines.finalize) else {
		return;
	};

	let max_dim = device.limits().max_compute_workgroups_per_dimension.max(1);
	if state.compute_reported.get().is_none()
		&& !state.active_views.is_empty()
		&& requested_world_tree_mode().is_some()
	{
		info!(
			target: "maybraid.tree_field",
			plants = state.plant_count, branches = state.branch_count,
			leaves = state.leaf_count,
			"GPU catalog selection dispatched"
		);
		let _ = state.compute_reported.set(());
	}
	for (view, work) in &mut state.views {
		if !state.active_views.contains(view) {
			continue;
		}
		if !work.selection.pending {
			continue;
		}
		let wood = select_dispatch_size(work.visible_branches, SELECT_WORKGROUP, max_dim);
		let leaf = select_dispatch_size(work.visible_leaves, SELECT_WORKGROUP, max_dim);
		render_context.command_encoder().clear_buffer(&work.counters, 0, None);
		{
			let mut pass =
				render_context.command_encoder().begin_compute_pass(&ComputePassDescriptor {
					label: Some("tree_select"),
					..default()
				});
			if work.visible_branches > 0 {
				pass.set_bind_group(0, &work.select_wood_bg, &[]);
				pass.set_pipeline(select_wood);
				pass.dispatch_workgroups(wood.x, wood.y, wood.z);
			}
			if work.visible_leaves > 0 {
				pass.set_bind_group(0, &work.select_foliage_bg, &[]);
				pass.set_pipeline(select_foliage);
				pass.dispatch_workgroups(leaf.x, leaf.y, leaf.z);
			}
			pass.set_bind_group(0, &work.finalize_bg, &[]);
			pass.set_pipeline(finalize);
			pass.dispatch_workgroups(1, 1, 1);
		}
		work.selection.submitted();
		if *audit::ENABLED && work.pass == TreePass::Camera {
			audit::sample(&device, render_context.command_encoder(), work);
		}
		if let Some(encode) = encode.as_deref_mut() {
			GroveSubmit::record_select(
				encode,
				true,
				true,
				work.visible_branches,
				work.visible_leaves,
			);
		}
	}
}

fn tree_color_format(view: &ExtractedView, target: Option<&ViewTarget>) -> TextureFormat {
	target.map(ViewTarget::main_texture_format).unwrap_or(view.target_format)
}

fn queue_tree(
	pipeline_cache: Res<PipelineCache>,
	mut pipelines: Option<ResMut<TreePipelines>>,
	mut opaque_phases: ResMut<ViewBinnedRenderPhases<Opaque3d>>,
	opaque_draw_functions: Res<DrawFunctions<Opaque3d>>,
	views: Query<(&ExtractedView, &RenderVisibleEntities, &Msaa, Option<&ViewTarget>)>,
	presenters: Query<&TreeFieldPresenter>,
	dirty: Res<DirtySpecializations>,
	mut pending: ResMut<PendingTreeQueues>,
	mut queued: Local<MainEntityHashSet>,
	mut queued_format: Local<HashMap<RetainedViewEntity, (TextureFormat, u32)>>,
	extracted: Option<Res<ExtractedTreeField>>,
	capability: Option<Res<GrassGpuCapability>>,
	mut encode: ResMut<GroveEncodeStats>,
) {
	let Some(extracted) = extracted else {
		return;
	};
	let Some(capability) = capability else {
		return;
	};
	let Some(pipelines) = pipelines.as_mut() else {
		return;
	};
	if !capability.submits() {
		return;
	}
	let draw_wood = opaque_draw_functions.read().id::<DrawTreeWood>();
	let draw_foliage = opaque_draw_functions.read().id::<DrawTreeFoliage>();
	for (view, visible, msaa, view_target) in &views {
		if !view_submits_tree(view, extracted.shadow_mode) {
			continue;
		}
		let Some(phase) = opaque_phases.get_mut(&view.retained_view_entity) else {
			continue;
		};
		let Some(visible_entities) = visible.get::<TreeFieldPresenter>() else {
			continue;
		};
		let format = tree_color_format(view, view_target);
		let format_changed = queued_format
			.insert(view.retained_view_entity, (format, msaa.samples()))
			!= Some((format, msaa.samples()));
		let pending_queues = pending.prepare_for_new_frame(view.retained_view_entity);
		for &main_entity in dirty.iter_to_dequeue(view.retained_view_entity, visible_entities) {
			phase.remove(main_entity);
		}
		if format_changed {
			for (_render_entity, main_entity) in visible_entities.iter_visible() {
				phase.remove(*main_entity);
			}
		}
		let queue_targets: Vec<_> = if format_changed {
			visible_entities.iter_visible().map(|(render, main)| (*render, *main)).collect()
		} else {
			dirty
				.iter_to_queue(
					view.retained_view_entity,
					visible_entities,
					&pending_queues.prev_frame,
					&mut queued,
				)
				.map(|(render, main)| (*render, *main))
				.collect()
		};
		for (render_entity, main_entity) in &queue_targets {
			let Ok(presenter) = presenters.get(*render_entity) else {
				continue;
			};
			let (variants, draw_function, asset_id, alpha_to_coverage) = match presenter {
				TreeFieldPresenter::Wood => (
					&mut pipelines.wood_variants,
					draw_wood,
					AssetId::<Mesh>::default().untyped(),
					false,
				),
				TreeFieldPresenter::Foliage => (
					&mut pipelines.foliage_variants,
					draw_foliage,
					AssetId::<StandardMaterial>::default().untyped(),
					true,
				),
			};
			let partition =
				Partition::camera(msaa.samples(), capability.mode == GrassGpuMode::GpuDriven);
			let stage = paint::Stage::for_view(alpha_to_coverage, msaa.samples(), partition);
			let key = TreeDrawKey { msaa: msaa.samples(), format, alpha_to_coverage, stage };
			let Ok(pipeline) = variants.specialize(&pipeline_cache, key) else {
				continue;
			};
			let early = if world_surface::tree_depth()
				&& msaa.samples() == 1
				&& partition != Partition::Crowns
				&& !vegetation_grass_field::GroveDrawMask::camera().coverage
			{
				match stage {
					paint::Stage::Wood => Some(paint::Stage::WoodDepth),
					paint::Stage::Visible => Some(paint::Stage::LeafDepth),
					_ => None,
				}
				.and_then(|stage| {
					variants.specialize(&pipeline_cache, TreeDrawKey { stage, ..key }).ok()
				})
			} else {
				None
			};
			if stage == paint::Stage::Visible {
				let Ok(coverage) = variants.specialize(
					&pipeline_cache,
					TreeDrawKey { stage: paint::Stage::Coverage, ..key },
				) else {
					continue;
				};
				if partition == Partition::Crowns {
					use paint::Stage::{BodyDepth, CrownVisible, FringeDepth};
					let [Ok(body), Ok(fringe), Ok(shade)] = [BodyDepth, FringeDepth, CrownVisible]
						.map(|stage| {
							variants.specialize(&pipeline_cache, TreeDrawKey { stage, ..key })
						})
					else {
						continue;
					};
					pipelines.crowns.insert(pipeline, [body, fringe, shade]);
				}
				pipelines.coverage.insert(pipeline, coverage);
			}
			if let Some(depth) = early {
				pipelines.early.insert(pipeline, depth);
			}
			// Specialize even in measurement runs. Only suppress the opaque
			// phase item, leaving compute and any shadow queues unchanged.
			let masked = match presenter {
				TreeFieldPresenter::Wood => vegetation_grass_field::GroveDrawMask::camera().wood,
				TreeFieldPresenter::Foliage => {
					vegetation_grass_field::GroveDrawMask::camera().foliage
				}
			};
			if masked {
				continue;
			}
			phase.add(
				Opaque3dBatchSetKey {
					draw_function,
					pipeline,
					material_bind_group_index: None,
					lightmap_slab: None,
					slabs: MeshSlabs::default(),
				},
				Opaque3dBinKey { asset_id },
				(*render_entity, *main_entity),
				InputUniformIndex::default(),
				BinnedRenderPhaseType::NonMesh,
			);
			encode.draws += stage.draw_count();
			if alpha_to_coverage && partition == Partition::Fronds {
				encode.draws += 2 * TREE_LOD_COUNT as u32;
			}
			if pipelines.crowns.contains_key(&pipeline) {
				let mask = vegetation_grass_field::GroveDrawMask::camera();
				let passes = u32::from(!mask.body)
					+ u32::from(!mask.fringe)
					+ u32::from(crown::visible(mask).is_some());
				encode.draws += TREE_LOD_COUNT as u32 * passes;
			}
		}
	}
}

type DrawTreeWood = (SetItemPipeline, SetVegetationShadowReceive, DrawTreeWoodCommand);
type DrawTreeFoliage = (SetItemPipeline, SetVegetationShadowReceive, DrawTreeFoliageCommand);

struct DrawTreeWoodCommand<const EARLY: bool = false>;
struct DrawTreeFoliageCommand<const EARLY: bool = false>;

impl<const EARLY: bool, P: PhaseItem> RenderCommand<P> for DrawTreeWoodCommand<EARLY> {
	type Param = (SRes<TreeGpuState>, SRes<TreeTemplates>, SRes<GrassGpuCapability>);
	type ViewQuery = &'static ExtractedView;
	type ItemQuery = ();

	fn render<'w>(
		_item: &P,
		view: bevy::ecs::query::ROQueryItem<'w, '_, Self::ViewQuery>,
		_entity: Option<bevy::ecs::query::ROQueryItem<'w, '_, Self::ItemQuery>>,
		(state, templates, capability): SystemParamItem<'w, '_, Self::Param>,
		pass: &mut TrackedRenderPass<'w>,
	) -> RenderCommandResult {
		let state = state.into_inner();
		let templates = templates.into_inner();
		let capability = capability.into_inner();
		let Some(work) = state.views.get(&view.retained_view_entity) else {
			return RenderCommandResult::Skip;
		};
		pass.insert_debug_marker(if EARLY {
			"grove/wood-prepass"
		} else if work.pass.fitted_wood() {
			"grove/wood-proxy"
		} else {
			"grove/wood"
		});
		for lod in 0..TREE_LOD_COUNT {
			let template =
				if work.pass.fitted_wood() { &templates.proxy } else { &templates.wood[lod] };
			pass.set_bind_group(0, &work.wood_draw_bgs[lod], &[]);
			pass.set_vertex_buffer(0, template.vertices.slice(..));
			pass.set_index_buffer(template.indices.slice(..), IndexFormat::Uint32);
			draw_lod(pass, capability, work, template.index_count, work.cpu_wood_counts[lod], lod);
		}
		if EARLY || work.pass != TreePass::Camera {
			return RenderCommandResult::Success;
		}
		report_world_draw(
			&state.draw_reported[0],
			"wood",
			state,
			capability,
			&work.cpu_wood_counts,
			false,
			false,
		);
		RenderCommandResult::Success
	}
}

impl<const EARLY: bool, P: bevy::render::render_phase::CachedRenderPipelinePhaseItem>
	RenderCommand<P> for DrawTreeFoliageCommand<EARLY>
{
	type Param = (
		SRes<TreeGpuState>,
		SRes<TreeTemplates>,
		SRes<GrassGpuCapability>,
		SRes<TreePipelines>,
		SRes<PipelineCache>,
	);
	type ViewQuery = &'static ExtractedView;
	type ItemQuery = ();

	fn render<'w>(
		item: &P,
		view: bevy::ecs::query::ROQueryItem<'w, '_, Self::ViewQuery>,
		_entity: Option<bevy::ecs::query::ROQueryItem<'w, '_, Self::ItemQuery>>,
		(state, templates, capability, pipelines, cache): SystemParamItem<'w, '_, Self::Param>,
		pass: &mut TrackedRenderPass<'w>,
	) -> RenderCommandResult {
		let state = state.into_inner();
		let templates = templates.into_inner();
		let capability = capability.into_inner();
		let Some(work) = state.views.get(&view.retained_view_entity) else {
			return RenderCommandResult::Skip;
		};
		let draw = |pass: &mut TrackedRenderPass<'w>, base: usize| {
			for lod in 0..TREE_LOD_COUNT {
				let template =
					if work.pass.fitted_leaves() { &templates.proxy } else { &templates.leaf[lod] };
				pass.set_bind_group(0, &work.foliage_draw_bgs[lod], &[]);
				pass.set_vertex_buffer(0, template.vertices.slice(..));
				let indices = match &templates.crowns {
					Some(buffers)
						if base >= crown::BODY
							&& !(work.partition == Partition::Fronds && base == crown::BODY) =>
					{
						&buffers[lod]
					}
					_ => &template.indices,
				};
				pass.set_index_buffer(indices.slice(..), IndexFormat::Uint32);
				draw_lod(
					pass,
					capability,
					work,
					template.index_count,
					work.cpu_foliage_counts[lod],
					lod + base,
				);
			}
		};
		if EARLY {
			pass.insert_debug_marker("grove/leaf-prepass");
			draw(pass, TREE_LOD_COUNT);
			work.early_leaves.store(true, std::sync::atomic::Ordering::Relaxed);
			static ENCODED: OnceLock<()> = OnceLock::new();
			ENCODED.get_or_init(|| info!("tree depth encoded in camera prepass"));
			return RenderCommandResult::Success;
		}
		if work.partition == Partition::Fronds {
			pass.insert_debug_marker("grove/straight-fronds");
			draw(pass, 2 * TREE_LOD_COUNT);
			pass.insert_debug_marker("grove/indexed-crowns");
			draw(pass, 3 * TREE_LOD_COUNT);
		}
		let color = item.cached_pipeline();
		let coverage = pipelines.coverage.get(&color).copied();
		if let Some(coverage) = coverage {
			// Fall back to local coverage unless this view actually encoded
			// the shared prepass. Never write depth without a ready color
			// pipeline, including during initial specialization.
			let cache = cache.into_inner();
			let (Some(depth), Some(shade)) =
				(cache.get_render_pipeline(coverage), cache.get_render_pipeline(color))
			else {
				return RenderCommandResult::Skip;
			};
			let mask = vegetation_grass_field::GroveDrawMask::camera();
			let mut crown_shade = None;
			if work.partition == Partition::Crowns {
				let Some(ids) = pipelines.crowns.get(&color) else {
					return RenderCommandResult::Skip;
				};
				let [Some(body), Some(fringe), Some(visible)] =
					ids.map(|id| cache.get_render_pipeline(id))
				else {
					return RenderCommandResult::Skip;
				};
				if !mask.body {
					pass.insert_debug_marker("grove/crown-body-depth");
					pass.set_render_pipeline(body);
					draw(pass, crown::BODY);
				}
				if !mask.fringe {
					pass.insert_debug_marker("grove/crown-fringe-depth");
					pass.set_render_pipeline(fringe);
					draw(pass, crown::FRINGE);
				}
				crown_shade = crown::visible(mask).map(|base| (visible, base));
			}
			if !work.early_leaves.load(std::sync::atomic::Ordering::Relaxed) {
				pass.insert_debug_marker("grove/foliage-coverage");
				pass.set_render_pipeline(depth);
				draw(pass, TREE_LOD_COUNT);
			}
			if let Some((visible, base)) = crown_shade {
				pass.insert_debug_marker("grove/crown-visible");
				pass.set_render_pipeline(visible);
				draw(pass, base);
			}
			pass.set_render_pipeline(shade);
			pass.insert_debug_marker("grove/foliage-visible");
		} else {
			pass.insert_debug_marker(if work.pass.fitted_leaves() {
				"grove/foliage-proxy"
			} else {
				"grove/foliage"
			});
		}
		draw(pass, TREE_LOD_COUNT);
		if work.pass != TreePass::Camera {
			return RenderCommandResult::Success;
		}
		report_world_draw(
			&state.draw_reported[1],
			"foliage",
			state,
			capability,
			&work.cpu_foliage_counts,
			coverage.is_some(),
			work.partition == Partition::Crowns,
		);
		RenderCommandResult::Success
	}
}

fn report_world_draw(
	reported: &OnceLock<()>,
	kind: &'static str,
	state: &TreeGpuState,
	capability: &GrassGpuCapability,
	cpu_counts: &[u32; TREE_LOD_COUNT],
	split_depth: bool,
	split_crowns: bool,
) {
	if reported.get().is_some()
		|| state.plant_count == 0
		|| !capability.submits()
		|| (capability.mode == GrassGpuMode::CpuSelect
			&& !cpu_counts.iter().any(|&count| count > 0))
		|| requested_world_tree_mode().is_none()
	{
		return;
	}
	reported.get_or_init(|| {
		info!(
			target: "maybraid.tree_field",
			kind, mode = ?capability.mode, generation = state.generation, plants = state.plant_count, split_depth, split_crowns,
			"camera draw encoded"
		);
	});
}

fn draw_lod<'a>(
	pass: &mut TrackedRenderPass<'a>,
	capability: &GrassGpuCapability,
	work: &'a ViewWork,
	index_count: u32,
	cpu_instances: u32,
	indirect_slot: usize,
) {
	match capability.mode {
		GrassGpuMode::GpuDriven => {
			pass.draw_indexed_indirect(
				&work.indirect,
				DRAW_INDEXED_INDIRECT_STRIDE * indirect_slot as u64,
			);
		}
		GrassGpuMode::CpuSelect => {
			if cpu_instances > 0 {
				pass.draw_indexed(0..index_count, 0, 0..cpu_instances);
			}
		}
		GrassGpuMode::Unsupported => {}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use crate::catalog::TreeCatalogOp;
	use crate::field::{TreeField, TreeFieldSettings};
	use crate::patch::TreePatch;
	use crate::recipe::TreeRecipe;

	#[test]
	fn cascade_guard_tracks_the_last_compaction_instead_of_each_frame() {
		let mut selection = TreeSelectionState::default();
		selection.observe_cascade(Mat4::IDENTITY, 0.5);
		assert!(selection.pending);
		selection.submitted();
		for delta in [0.065, 0.125] {
			selection.observe_cascade(Mat4::from_translation(Vec3::X * delta), 0.5);
			assert!(!selection.pending);
		}
		let moved = Mat4::from_translation(Vec3::X * 0.13);
		selection.observe_cascade(moved, 0.5);
		assert!(selection.pending);
		selection.submitted();
		selection.observe_cascade(moved, 0.75);
		assert!(selection.pending);
		selection.submitted();
		selection.observe_cascade(moved * Mat4::from_rotation_y(0.2), 0.75);
		assert!(selection.pending);
	}

	#[test]
	fn span_reuse_tracks_projection_residency_and_wind_but_ignores_animation_time() {
		let thresholds = LodThresholds::grove_tree();
		let mut view = look(Vec3::ZERO, Vec3::NEG_Z, thresholds);
		let key = CullKey::from_view(1, &view, thresholds);
		view.world_position.w += 1.;
		view.light_direction.x += 1.;
		assert!(key == CullKey::from_view(1, &view, thresholds));
		assert!(key != CullKey::from_view(2, &view, thresholds));
		let mut changed = thresholds;
		changed.near_m += 1.;
		assert!(key != CullKey::from_view(1, &view, changed));
		for i in 0..5 {
			let mut v = view;
			match i {
				0 => v.resolution.y *= 0.5,
				1 => v.resolution.w += 1.,
				2 => v.clip_from_world *= Mat4::from_rotation_y(0.01),
				3 => v.wind.w = v.wind.w.abs() + 0.5,
				_ => v.world_position.x += 0.1,
			}
			assert!(key != CullKey::from_view(1, &v, thresholds));
		}
	}

	#[test]
	fn moving_camera_reselects_foliage_without_invalidating_static_frames() {
		let mut selection = TreeSelectionState::default();
		selection.observe_camera(Vec3::ZERO, Mat4::IDENTITY, 0.0);
		assert!(selection.pending);
		selection.submitted();
		selection.observe_camera(Vec3::ZERO, Mat4::IDENTITY, 0.0);
		assert!(!selection.pending);
		selection.observe_camera(Vec3::ZERO, Mat4::from_rotation_y(0.1), 0.);
		assert_eq!(selection.pending, crate::select::cluster_culling());
		selection.submitted();
		selection.observe_camera(Vec3::X, Mat4::IDENTITY, 0.0);
		assert!(selection.pending);
		selection.invalidate(false);
		assert!(selection.pending, "retained grove spans must not erase camera invalidation");
	}

	#[test]
	fn selection_survives_clean_prepares_until_a_delayed_pipeline_submits() {
		let mut selection = TreeSelectionState::default();
		selection.invalidate(true);
		for _ in 0..8 {
			// The view is retained and clean while pipeline compilation blocks dispatch.
			selection.invalidate(false);
			assert!(selection.pending);
			assert_eq!(selection.submissions, 0);
		}
		selection.submitted();
		selection.invalidate(false);
		assert!(!selection.pending);
		assert_eq!(selection.submissions, 1);
		selection.invalidate(true);
		assert!(selection.pending, "a later catalog/view change requires fresh selection");
	}

	#[test]
	fn cpu_experiment_keeps_cpu_select_when_compute_is_available() {
		// Shared `GrassGpuCapability` is overwritten by later vegetation
		// plugins. Env `cpu` must still win, or draw kinds encode as GpuDriven.
		let first = GrassGpuCapability::from_compute(true)
			.with_requested_mode(Some(GrassGpuMode::CpuSelect));
		let last_writer = GrassGpuCapability::from_compute(true)
			.with_requested_mode(Some(GrassGpuMode::CpuSelect));
		assert_eq!(first.mode, GrassGpuMode::CpuSelect);
		assert_eq!(last_writer.mode, GrassGpuMode::CpuSelect);
		assert_ne!(last_writer.mode, GrassGpuMode::GpuDriven);
	}

	#[test]
	fn encode_counts_match_for_ten_and_thousand_groves() {
		let ten = GroveEncodeStats::woody_kind();
		let thousand = GroveEncodeStats::woody_kind();
		assert_eq!(ten.encode_only(), thousand.encode_only());
		assert!(ten.passes <= 1);
		assert!(ten.dispatches <= 3);
		assert!(ten.draws <= 6);
		assert_eq!(ten.uniform_writes, 1);
	}

	fn look(origin: Vec3, target: Vec3, thresholds: LodThresholds) -> GrassViewUniform {
		use bevy::camera::CameraProjection;
		let view_from_world = Transform::from_translation(origin)
			.looking_at(target, Vec3::Y)
			.to_matrix()
			.inverse();
		let projection = PerspectiveProjection {
			fov: 1.0,
			aspect_ratio: 16.0 / 9.0,
			near: 0.1,
			far: 400.0,
			..Default::default()
		};
		let clip = projection.get_clip_from_view() * view_from_world;
		GrassViewUniform {
			clip_from_world: clip,
			world_from_clip: clip.inverse(),
			world_position: origin.extend(0.0),
			prev_world_position: origin.extend(0.0),
			resolution: Vec4::new(1280.0, 720.0, 1.0, 0.0),
			wind: Vec4::new(0.0, 1.0, 0.0, 0.5),
			lod_distances: Vec4::new(0.0, thresholds.near_m, thresholds.mid_m, thresholds.card_m),
			lod_density: Vec4::new(
				thresholds.near_density,
				thresholds.mid_density,
				thresholds.card_density,
				thresholds.min_height_px,
			),
			counts: Vec4::ZERO,
			light_direction: Vec4::new(0.4, 0.8, 0.3, 0.0),
		}
	}

	/// Same sequence as [`refresh_tree_view`] then [`tree_compute`]: cull live
	/// records, [`GroveSubmit::plan`]/[`GroveSubmit::stamp`], skip select/finalize
	/// when `dirty` is false, still count the view-uniform write and draws.
	fn prepare_tree_compute(
		catalog: &TreeGroveCatalog,
		view: &GrassViewUniform,
		thresholds: LodThresholds,
		retained: &mut RetainedGroveFrame,
		last_bands: &mut HashMap<GroveId, u32>,
		force_rebuild: bool,
	) -> GroveEncodeStats {
		let groves = cull_woody_groves(
			view,
			thresholds,
			catalog.live_records(),
			&|id| last_bands.get(&id).copied(),
			0.5,
		);
		remember_bands(last_bands, &groves);
		let submit = GroveSubmit::plan(
			retained,
			1280,
			720,
			1.0,
			thresholds.card_m,
			groves,
			true,
			catalog.branch_slots() as u32,
			catalog.leaf_slots() as u32,
			force_rebuild,
		);
		let mut encode = GroveEncodeStats::default();
		let stamped = submit.stamp(retained, &mut encode, |_| false);
		encode.draws = 6;
		if stamped.dirty {
			GroveSubmit::record_select(
				&mut encode,
				true,
				true,
				stamped.work_branches,
				stamped.work_leaves,
			);
		}
		encode
	}

	#[test]
	fn clean_frame_skips_select_and_finalize_on_prepare_path() {
		let mut catalog = TreeGroveCatalog::render();
		let patch = TreePatch::isolated(1, Vec3::ZERO, TreeRecipe::storybook());
		let field = TreeField::rebuild([&patch], &TreeFieldSettings::default());
		catalog.apply(
			[TreeCatalogOp::Admit {
				id: GroveId(1),
				field: std::sync::Arc::new(field),
				truncated_plants: 0,
			}],
			crate::ADMISSION_BUDGET,
		);
		catalog.grove_residency = true;
		let thresholds = LodThresholds::grove_tree();
		let toward = look(Vec3::new(0.0, 10.0, 24.0), Vec3::new(0.0, 6.0, 0.0), thresholds);
		let mut retained = RetainedGroveFrame::default();
		let mut last_bands = HashMap::new();

		let stats1 = prepare_tree_compute(
			&catalog,
			&toward,
			thresholds,
			&mut retained,
			&mut last_bands,
			false,
		);
		assert_eq!(stats1.uniform_writes, 1);
		assert_eq!(stats1.draws, 6);
		assert!(stats1.dispatches > 0, "first frame still selects");
		assert_eq!(stats1.retained_clean, 0);
		assert!(!retained.groves.is_empty());

		let stats2 = prepare_tree_compute(
			&catalog,
			&toward,
			thresholds,
			&mut retained,
			&mut last_bands,
			false,
		);
		assert_eq!(stats2.uniform_writes, 1);
		assert_eq!(stats2.draws, 6);
		assert_eq!(stats2.dispatches, 0, "clean frame must skip select/finalize");
		assert_eq!(stats2.span_uploads, 0);
		assert_eq!(stats2.retained_clean, 1);

		let far = TreePatch::isolated(2, Vec3::new(400.0, 0.0, 400.0), TreeRecipe::storybook());
		let far_field = TreeField::rebuild([&far], &TreeFieldSettings::default());
		catalog.apply(
			[TreeCatalogOp::Admit {
				id: GroveId(2),
				field: std::sync::Arc::new(far_field),
				truncated_plants: 0,
			}],
			crate::ADMISSION_BUDGET,
		);
		let stats3 = prepare_tree_compute(
			&catalog,
			&toward,
			thresholds,
			&mut retained,
			&mut last_bands,
			false,
		);
		assert_eq!(stats3.dispatches, 0, "admit outside this view must not dirty select/finalize");
		assert_eq!(stats3.retained_clean, 1);
		assert_eq!(stats3.uniform_writes, 1);
		assert_eq!(stats3.draws, 6);
	}
}
