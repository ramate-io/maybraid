//! One opaque presenter. Population is incremental and independent of view count.
use crate::{stream::SLOTS, *};
use bevy::camera::{
	primitives::Aabb,
	visibility::{self, NoFrustumCulling, VisibilityClass},
};
use bevy::core_pipeline::core_3d::{
	Opaque3d, Opaque3dBatchSetKey, Opaque3dBinKey, CORE_3D_DEPTH_FORMAT,
};
use bevy::core_pipeline::schedule::camera_driver;
use bevy::ecs::system::{lifetimeless::SRes, SystemParamItem};
use bevy::light::NotShadowCaster;
use bevy::pbr::{LightEntity, Shadow, ShadowBatchSetKey, ShadowBinKey, CORE_3D_SHADOW_MAP_FORMAT};
use bevy::render::mesh::allocator::MeshSlabs;
use bevy::render::render_phase::{
	AddRenderCommand, BinnedRenderPhaseType, DrawFunctions, InputUniformIndex, PhaseItem,
	RenderCommand, RenderCommandResult, SetItemPipeline, TrackedRenderPass, ViewBinnedRenderPhases,
};
use bevy::render::render_resource::{
	binding_types::{sampler, storage_buffer_read_only_sized, storage_buffer_sized, texture_2d},
	*,
};
use bevy::render::renderer::{
	RenderAdapter, RenderContext, RenderDevice, RenderGraph, RenderQueue,
};
use bevy::render::sync_world::MainEntity;
use bevy::render::view::{ExtractedView, RenderVisibleEntities, RetainedViewEntity, ViewTarget};
use bevy::render::{
	extract_component::{ExtractComponent, ExtractComponentPlugin},
	extract_resource::ExtractResourcePlugin,
};
use bevy::render::{Render, RenderApp, RenderStartup, RenderSystems};
use bevy::{asset::embedded_asset, prelude::*, shader::load_shader_library};
use std::{
	collections::{BTreeMap, BTreeSet, HashMap},
	sync::Arc,
};
use vegetation_grass_field::{RangeArena, RangeSpan};
use vegetation_shaders::shadows::{
	SetVegetationShadowReceive, ShadowReceiverLayout, ShadowReceiverPlugin,
};
use vegetation_shaders::VegetationWeslPlugin;
#[derive(Component, Clone, ExtractComponent)]
#[require(VisibilityClass)]
#[component(on_add = visibility::add_visibility_class::<RockPresenter>)]
#[extract_app(RenderApp)]
pub struct RockPresenter;
fn spawn_presenter(mut commands: Commands) {
	commands.spawn((
		Name::new("RockPresenter"),
		RockPresenter,
		Visibility::default(),
		Transform::default(),
		Aabb::default(),
		NoFrustumCulling,
		NotShadowCaster,
	));
}
// The render app owns the adapter. Admit the physical stream only after
// startup has accepted the matching renderer. Headless worlds can still
// drive the stream independently for collision tests.
#[derive(Clone, Resource, Default)]
struct Supported(std::sync::Arc<std::sync::atomic::AtomicBool>);

pub fn install(app: &mut App) {
	if app.get_sub_app(RenderApp).is_none() {
		return;
	}
	if app.is_plugin_added::<bevy::gizmos::GizmoPlugin>() {
		app.add_systems(Update, bounds.after(RockSystems));
	}
	if !app.is_plugin_added::<VegetationWeslPlugin>() {
		app.add_plugins(VegetationWeslPlugin);
	}
	if !app.is_plugin_added::<ShadowReceiverPlugin>() {
		app.add_plugins(ShadowReceiverPlugin);
	}
	load_shader_library!(app, "record.wesl");
	load_shader_library!(app, "stone.wesl");
	embedded_asset!(app, "populate.wesl");
	embedded_asset!(app, "select.wesl");
	embedded_asset!(app, "draw.wesl");
	app.add_plugins((
		ExtractResourcePlugin::<RockField>::default(),
		ExtractComponentPlugin::<RockPresenter>::default(),
	))
	.add_systems(Startup, spawn_presenter);
	let supported = Supported::default();
	let gate = supported.clone();
	app.configure_sets(
		Update,
		RockSystems.run_if(move || gate.0.load(std::sync::atomic::Ordering::Relaxed)),
	);
	app.sub_app_mut(RenderApp)
		.insert_resource(supported)
		.add_render_command::<Opaque3d, DrawRock>()
		.add_render_command::<Shadow, CastRock>()
		.add_systems(RenderStartup, init)
		.add_systems(
			Render,
			(
				prepare.in_set(RenderSystems::PrepareResources),
				queue.in_set(RenderSystems::Queue),
				queue_shadows.in_set(RenderSystems::Queue),
			),
		)
		.add_systems(RenderGraph, compute.before(camera_driver));
}

const STRIDE: usize = 64;
const SLOT_BYTES: usize = CAPACITY * STRIDE;
const COUNT: usize = SLOTS * CAPACITY * 3;
#[derive(Resource)]
struct Pipelines {
	paint: TextureView,
	filter: Sampler,
	camera_enabled: bool,
	shadow: CachedRenderPipelineId,
	populate: CachedComputePipelineId,
	select: CachedComputePipelineId,
	source: BindGroupLayoutDescriptor,
	selection: BindGroupLayoutDescriptor,
	draw: BindGroupLayoutDescriptor,
	draw_variants: Variants<RenderPipeline, RockDrawSpecializer>,
}

#[derive(Copy, Clone, PartialEq, Eq, Hash, SpecializerKey)]
struct RockDrawKey {
	msaa: u32,
	format: TextureFormat,
}

struct RockDrawSpecializer;

impl Specializer<RenderPipeline> for RockDrawSpecializer {
	type Key = RockDrawKey;

	fn specialize(
		&self,
		key: Self::Key,
		descriptor: &mut RenderPipelineDescriptor,
	) -> Result<Canonical<Self::Key>, BevyError> {
		descriptor.multisample.count = key.msaa;
		if let Some(fragment) = descriptor.fragment.as_mut() {
			if let Some(Some(target)) = fragment.targets.first_mut() {
				target.format = key.format;
			}
		}
		Ok(key)
	}
}
fn supported(flags: DownlevelFlags, limit: u32) -> bool {
	flags.contains(
		DownlevelFlags::COMPUTE_SHADERS
			| DownlevelFlags::VERTEX_STORAGE
			| DownlevelFlags::INDIRECT_EXECUTION,
	) && limit >= 4
}

fn init(
	support: Res<Supported>,
	mut commands: Commands,
	device: Res<RenderDevice>,
	queue: Res<RenderQueue>,
	adapter: Res<RenderAdapter>,
	assets: Res<AssetServer>,
	cache: Res<PipelineCache>,
	shadow_layout: Res<ShadowReceiverLayout>,
) {
	if !supported(
		adapter.get_downlevel_capabilities().flags,
		device.limits().max_storage_buffers_per_shader_stage,
	) {
		warn!("Rock field disabled on adapter without storage, compute or indirect support");
		return;
	}
	let read = || storage_buffer_read_only_sized(false, None);
	let write = || storage_buffer_sized(false, None);
	let source = BindGroupLayoutDescriptor::new(
		"rock source",
		&BindGroupLayoutEntries::sequential(ShaderStages::COMPUTE, (read(), read(), write())),
	);
	let selection = BindGroupLayoutDescriptor::new(
		"rock selection",
		&BindGroupLayoutEntries::sequential(
			ShaderStages::COMPUTE,
			(read(), read(), write(), write()),
		),
	);
	let draw = BindGroupLayoutDescriptor::new(
		"rock draw",
		&BindGroupLayoutEntries::sequential(
			ShaderStages::VERTEX | ShaderStages::FRAGMENT,
			(
				read(),
				read(),
				read(),
				texture_2d(TextureSampleType::Float { filterable: true }),
				sampler(SamplerBindingType::Filtering),
			),
		),
	);
	let pipeline = |name: &'static str, layout: BindGroupLayoutDescriptor| {
		cache.queue_compute_pipeline(ComputePipelineDescriptor {
			label: Some(name.into()),
			layout: vec![layout],
			shader: assets.load(format!("embedded://terrain_rock_field/{name}.wesl")),
			..default()
		})
	};
	let populate = pipeline("populate", source.clone());
	let select = pipeline("select", selection.clone());
	let rock_shader: Handle<Shader> = assets.load("embedded://terrain_rock_field/draw.wesl");
	// All camera and shadow views share one small lattice across the world.
	let paint = device
		.create_texture_with_data(
			&queue,
			&TextureDescriptor {
				label: Some("rock mineral wash"),
				size: Extent3d { width: 256, height: 256, depth_or_array_layers: 1 },
				mip_level_count: 1,
				sample_count: 1,
				dimension: TextureDimension::D2,
				format: TextureFormat::R8Unorm,
				usage: TextureUsages::TEXTURE_BINDING | TextureUsages::COPY_DST,
				view_formats: &[],
			},
			TextureDataOrder::default(),
			&vegetation_shaders::wesl::hash::lattice(256, false),
		)
		.create_view(&default());
	let filter = device.create_sampler(&SamplerDescriptor {
		address_mode_u: AddressMode::Repeat,
		address_mode_v: AddressMode::Repeat,
		mag_filter: FilterMode::Linear,
		min_filter: FilterMode::Linear,
		..default()
	});
	let mode = std::env::var("MAYBRAID_ROCK_DRAW").unwrap_or_default();
	let two_sided = matches!(mode.as_str(), "two-sided" | "reference");
	let base_descriptor = RenderPipelineDescriptor {
		label: Some("rock faces".into()),
		layout: vec![draw.clone(), shadow_layout.0.clone()],
		vertex: VertexState { shader: rock_shader.clone(), ..default() },
		fragment: Some(FragmentState {
			shader: rock_shader,
			shader_defs: vec![
				bevy::shader::ShaderDefVal::Bool(
					"ROCK_HASH".into(),
					matches!(mode.as_str(), "hash" | "reference"),
				),
				bevy::shader::ShaderDefVal::Bool("ROCK_DETAIL".into(), mode != "no-detail"),
				bevy::shader::ShaderDefVal::Bool("ROCK_RECEIVE".into(), mode != "no-receive"),
			],
			targets: vec![Some(ColorTargetState {
				format: TextureFormat::Rgba8UnormSrgb,
				blend: None,
				write_mask: ColorWrites::ALL,
			})],
			..default()
		}),
		primitive: PrimitiveState { cull_mode: (!two_sided).then_some(Face::Back), ..default() },
		depth_stencil: Some(DepthStencilState {
			format: CORE_3D_DEPTH_FORMAT,
			depth_write_enabled: Some(true),
			depth_compare: Some(CompareFunction::GreaterEqual),
			stencil: default(),
			bias: default(),
		}),
		..default()
	};
	let mut depth = base_descriptor.clone();
	// Shadow casters must remain two-sided, including low sun angles.
	depth.primitive.cull_mode = None;
	depth.label = Some("rock shadow".into());
	depth.layout.truncate(1);
	depth.fragment = None;
	if let Some(z) = depth.depth_stencil.as_mut() {
		z.format = CORE_3D_SHADOW_MAP_FORMAT;
	}
	let shadow = cache.queue_render_pipeline(depth);
	support.0.store(true, std::sync::atomic::Ordering::Relaxed);
	commands.insert_resource(Pipelines {
		paint,
		filter,
		camera_enabled: mode != "off",
		shadow,
		populate,
		select,
		source,
		selection,
		draw,
		draw_variants: Variants::new(RockDrawSpecializer, base_descriptor),
	});
}

struct Work {
	kind: &'static str,
	camera: Buffer,
	args: Buffer,
	select: BindGroup,
	draw: BindGroup,
	ready: bool,
}
#[derive(Resource)]
struct State {
	source: Buffer,
	dirty: Buffer,
	records: Buffer,
	populate: BindGroup,
	pending: BTreeSet<u32>,
	arena: RangeArena,
	slots: BTreeMap<Owner, (RangeSpan, Arc<Patch>)>,
	revision: u64,
	views: HashMap<RetainedViewEntity, Work>,
}
fn buffer(device: &RenderDevice, n: usize, usage: BufferUsages) -> Buffer {
	device.create_buffer(&BufferDescriptor {
		label: Some("rock field"),
		size: n as u64,
		usage: BufferUsages::STORAGE | BufferUsages::COPY_DST | usage,
		mapped_at_creation: false,
	})
}
impl State {
	fn new(device: &RenderDevice, cache: &PipelineCache, p: &Pipelines) -> Self {
		let source = buffer(device, SLOTS * SLOT_BYTES, BufferUsages::empty());
		let dirty = buffer(device, SLOTS * 4, BufferUsages::empty());
		let records = buffer(device, COUNT * STRIDE, BufferUsages::empty());
		let populate = device.create_bind_group(
			Some("rock source"),
			&cache.get_bind_group_layout(&p.source),
			&BindGroupEntries::sequential((
				source.as_entire_binding(),
				dirty.as_entire_binding(),
				records.as_entire_binding(),
			)),
		);
		Self {
			source,
			dirty,
			records,
			populate,
			arena: RangeArena::with_cap(SLOTS as u32),
			slots: default(),
			pending: default(),
			revision: u64::MAX,
			views: default(),
		}
	}
	fn sync(&mut self, field: &RockField, queue: &RenderQueue) -> usize {
		if self.revision == field.revision {
			return 0;
		}
		self.revision = field.revision;
		let mut writes = BTreeSet::new();
		self.slots.retain(|cell, (span, _)| {
			if field.patches.contains_key(cell) {
				return true;
			}
			self.arena.free(*span);
			writes.insert(span.offset);
			false
		});
		for (&cell, patch) in &field.patches {
			let offset = match self.slots.get_mut(&cell) {
				Some((span, old)) => {
					if Arc::ptr_eq(old, patch) {
						continue;
					}
					*old = patch.clone();
					span.offset
				}
				None => {
					let span = self.arena.alloc(1);
					if span.count == 0 || span.offset as usize >= SLOTS {
						continue;
					}
					self.slots.insert(cell, (span, patch.clone()));
					span.offset
				}
			};
			writes.remove(&offset);
			let bytes = encode(patch);
			queue.write_buffer(&self.source, offset as u64 * SLOT_BYTES as u64, &bytes);
			self.pending.insert(offset);
		}
		for offset in writes {
			queue.write_buffer(&self.source, offset as u64 * SLOT_BYTES as u64, &[0; SLOT_BYTES]);
			self.pending.insert(offset);
		}
		if self.pending.is_empty() {
			return 0;
		}
		let bytes: Vec<_> = self.pending.iter().flat_map(|v| v.to_le_bytes()).collect();
		queue.write_buffer(&self.dirty, 0, &bytes);
		bytes.len() + self.pending.len() * SLOT_BYTES
	}
}
fn encode(patch: &Patch) -> [u8; SLOT_BYTES] {
	let mut out = [0; SLOT_BYTES];
	let hue = (patch.owner.0 as f32 * 0.277 + patch.owner.1 as f32 * 0.638).rem_euclid(1.) + 0.01;
	for (dest, b) in out.chunks_exact_mut(STRIDE).zip(&patch.blocks) {
		let values = [
			b.center.extend(b.id.recipe as u32 as f32),
			b.half.extend(b.profile_seed() as f32),
			Vec4::new(b.yaw.cos(), b.yaw.sin(), b.dip.cos(), b.dip.sin()),
			Vec4::new(b.tone, b.water_level.unwrap_or(-1.0e20), hue, b.support),
		];
		for (word, n) in dest.chunks_exact_mut(4).zip(values.into_iter().flat_map(|v| v.to_array()))
		{
			word.copy_from_slice(&n.to_le_bytes());
		}
	}
	out
}
impl Work {
	fn new(device: &RenderDevice, cache: &PipelineCache, p: &Pipelines, records: &Buffer) -> Self {
		let camera = buffer(device, 96, BufferUsages::empty());
		let args = buffer(device, 16, BufferUsages::INDIRECT | BufferUsages::COPY_SRC);
		let visible = buffer(device, COUNT * 4, BufferUsages::empty());
		let select = device.create_bind_group(
			Some("select rocks"),
			&cache.get_bind_group_layout(&p.selection),
			&BindGroupEntries::sequential((
				camera.as_entire_binding(),
				records.as_entire_binding(),
				visible.as_entire_binding(),
				args.as_entire_binding(),
			)),
		);
		let draw = device.create_bind_group(
			Some("draw rocks"),
			&cache.get_bind_group_layout(&p.draw),
			&BindGroupEntries::sequential((
				camera.as_entire_binding(),
				records.as_entire_binding(),
				visible.as_entire_binding(),
				&p.paint,
				&p.filter,
			)),
		);
		Self { kind: "camera", camera, args, select, draw, ready: false }
	}
}
fn prepare(
	mut commands: Commands,
	mut state: Option<ResMut<State>>,
	field: Option<Res<RockField>>,
	device: Res<RenderDevice>,
	queue: Res<RenderQueue>,
	cache: Res<PipelineCache>,
	p: Option<Res<Pipelines>>,
	views: Query<(&ExtractedView, Has<Camera3d>, Option<&LightEntity>)>,
) {
	let (Some(p), Some(field)) = (p, field) else { return };
	if field.patches.is_empty() {
		if state.is_some() {
			commands.remove_resource::<State>();
		}
		return;
	}
	let Some(s) = state.as_deref_mut() else {
		commands.insert_resource(State::new(&device, &cache, &p));
		return;
	};
	let start = std::time::Instant::now();
	let bytes = s.sync(&field, &queue);
	let submitted = || {
		views.iter().filter_map(|(v, camera, light)| {
			(camera || matches!(light, Some(LightEntity::Directional { .. }))).then_some(v)
		})
	};
	s.views.retain(|key, _| submitted().any(|v| &v.retained_view_entity == key));
	for view in submitted() {
		let w = s
			.views
			.entry(view.retained_view_entity)
			.or_insert_with(|| Work::new(&device, &cache, &p, &s.records));
		let clip = view
			.clip_from_world
			.unwrap_or_else(|| view.clip_from_view * view.world_from_view.to_matrix().inverse());
		let eye = view.world_from_view.translation().extend(view.viewport.w as f32);
		let fov = if view.target_format == CORE_3D_SHADOW_MAP_FORMAT {
			-view.clip_from_view.y_axis.y.abs()
		} else {
			2. * (1. / view.clip_from_view.y_axis.y.abs()).atan()
		};
		let data: Vec<_> = clip
			.to_cols_array()
			.into_iter()
			.chain(eye.to_array())
			.chain([fov, field.debug as u8 as f32, 0., 0.])
			.flat_map(f32::to_le_bytes)
			.collect();
		queue.write_buffer(&w.camera, 0, &data);
		queue.write_buffer(&w.args, 0, &[144, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
		w.ready = false;
		w.kind = if fov < 0. { "cascade" } else { "camera" };
	}
	if field.diagnostics {
		let count: usize = field.patches.values().map(|p| p.blocks.len()).sum();
		info!(
			"rock-field patches={} structural={} views={} upload={} resident={} prepare_us={}",
			s.slots.len(),
			count,
			s.views.len(),
			bytes + 112 * s.views.len(),
			SLOTS * (SLOT_BYTES + 4) + COUNT * STRIDE + s.views.len() * (112 + COUNT * 4),
			start.elapsed().as_micros()
		);
	}
}
fn compute(
	mut context: RenderContext,
	device: Res<RenderDevice>,
	field: Option<Res<RockField>>,
	mut state: Option<ResMut<State>>,
	p: Option<Res<Pipelines>>,
	cache: Res<PipelineCache>,
) {
	let (Some(s), Some(p)) = (state.as_deref_mut(), p) else { return };
	let (Some(populate), Some(select)) =
		(cache.get_compute_pipeline(p.populate), cache.get_compute_pipeline(p.select))
	else {
		return;
	};
	let mut pass = context
		.command_encoder()
		.begin_compute_pass(&ComputePassDescriptor { label: Some("rocks"), ..default() });
	if !s.pending.is_empty() {
		pass.set_pipeline(populate);
		pass.set_bind_group(0, &s.populate, &[]);
		pass.dispatch_workgroups(s.pending.len() as u32, 1, 1);
		s.pending.clear();
	}
	pass.set_pipeline(select);
	for w in s.views.values_mut() {
		pass.set_bind_group(0, &w.select, &[]);
		pass.dispatch_workgroups(COUNT.div_ceil(64) as u32, 1, 1);
		w.ready = true;
	}
	drop(pass);
	if field.is_some_and(|f| f.diagnostics) {
		for w in s.views.values() {
			// Only a diagnostic copy of the indirect instance count. Nothing
			// in generation, streaming or collision waits for this callback.
			let staging = device.create_buffer(&BufferDescriptor {
				label: Some("rock telemetry"),
				size: 4,
				usage: BufferUsages::COPY_DST | BufferUsages::MAP_READ,
				mapped_at_creation: false,
			});
			let encoder = context.command_encoder();
			encoder.copy_buffer_to_buffer(&w.args, 4, &staging, 0, 4);
			let result = staging.clone();
			let view = w.kind;
			encoder.map_buffer_on_submit(&staging, MapMode::Read, .., move |status| {
				if status.is_err() {
					return;
				}
				if let Ok(bytes) = result.slice(..).get_mapped_range() {
					let n = u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]);
					info!("rock-field {view} selected={n}");
				}
				result.unmap();
			});
		}
	}
}
fn rock_color_format(view: &ExtractedView, target: Option<&ViewTarget>) -> TextureFormat {
	target.map(ViewTarget::main_texture_format).unwrap_or(view.target_format)
}

fn queue(
	pipeline_cache: Res<PipelineCache>,
	mut pipelines: Option<ResMut<Pipelines>>,
	mut opaque_phases: ResMut<ViewBinnedRenderPhases<Opaque3d>>,
	opaque_draw_functions: Res<DrawFunctions<Opaque3d>>,
	views: Query<
		(&ExtractedView, &RenderVisibleEntities, &Msaa, Option<&ViewTarget>),
		With<Camera3d>,
	>,
	field: Option<Res<RockField>>,
) {
	let Some(pipelines) = pipelines.as_mut() else { return };
	if !pipelines.camera_enabled || field.is_none_or(|f| f.patches.is_empty()) {
		return;
	}
	let draw_rock = opaque_draw_functions.read().id::<DrawRock>();
	for (view, visible, msaa, view_target) in &views {
		let Some(phase) = opaque_phases.get_mut(&view.retained_view_entity) else {
			continue;
		};
		let Some(visible_entities) = visible.get::<RockPresenter>() else {
			continue;
		};
		let format = rock_color_format(view, view_target);
		for (render_entity, main_entity) in visible_entities.iter_visible() {
			phase.remove(*main_entity);
			let Ok(pipeline_id) = pipelines
				.draw_variants
				.specialize(&pipeline_cache, RockDrawKey { msaa: msaa.samples(), format })
			else {
				continue;
			};
			phase.add(
				Opaque3dBatchSetKey {
					draw_function: draw_rock,
					pipeline: pipeline_id,
					material_bind_group_index: None,
					lightmap_slab: None,
					slabs: MeshSlabs::default(),
				},
				Opaque3dBinKey { asset_id: AssetId::<Mesh>::default().untyped() },
				(*render_entity, *main_entity),
				InputUniformIndex::default(),
				BinnedRenderPhaseType::NonMesh,
			);
		}
	}
}

type DrawRock = (SetItemPipeline, SetVegetationShadowReceive, DrawRockCommand);

struct DrawRockCommand;

impl<P: PhaseItem> RenderCommand<P> for DrawRockCommand {
	type Param = Option<SRes<State>>;
	type ViewQuery = &'static ExtractedView;
	type ItemQuery = ();

	fn render<'w>(
		_item: &P,
		view: bevy::ecs::query::ROQueryItem<'w, '_, Self::ViewQuery>,
		_entity: Option<bevy::ecs::query::ROQueryItem<'w, '_, Self::ItemQuery>>,
		state: SystemParamItem<'w, '_, Self::Param>,
		pass: &mut TrackedRenderPass<'w>,
	) -> RenderCommandResult {
		let Some(state) = state else { return RenderCommandResult::Skip };
		let state = state.into_inner();

		let Some(work) = state.views.get(&view.retained_view_entity).filter(|w| w.ready) else {
			return RenderCommandResult::Skip;
		};
		pass.insert_debug_marker("terrain/rocks");
		pass.set_bind_group(0, &work.draw, &[]);
		pass.draw_indirect(&work.args, 0);
		RenderCommandResult::Success
	}
}

fn bounds(field: Res<RockField>, mut gizmos: Gizmos) {
	if !field.debug {
		return;
	}
	for (&key, patch) in &field.patches {
		let Some(rock) = patch.blocks.first() else { continue };
		let at = origin(key);
		let center = Vec3::new(at.x + SIDE * 0.5, rock.center.y, at.y + SIDE * 0.5);
		gizmos.cube(
			Transform::from_translation(center).with_scale(Vec3::new(SIDE, 12., SIDE)),
			Color::srgb(0.92, 0.75, 0.17),
		);
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn capability_and_shader_contract() {
		let f = DownlevelFlags::all();
		assert!(supported(f, 4));
		assert!(!supported(f, 3));
		for required in [
			DownlevelFlags::INDIRECT_EXECUTION,
			DownlevelFlags::COMPUTE_SHADERS,
			DownlevelFlags::VERTEX_STORAGE,
		] {
			assert!(!supported(f - required, 8));
		}
		assert_eq!(
			include_str!("record.wesl")
				.split("struct Camera")
				.next()
				.unwrap_or("")
				.matches("vec4<f32>")
				.count() * 16,
			STRIDE
		);
		assert!(include_str!("populate.wesl").contains(&format!("@workgroup_size({CAPACITY})")));
		assert_eq!(COUNT, 3 * SLOTS * CAPACITY);
		let b = Block {
			id: FeatureId { world: 42, owner: (-2, 4), recipe: Recipe::Crag, candidate: 7 },
			center: Vec3::X,
			half: Vec3::Y,
			yaw: 0.,
			dip: 0.,
			tone: 0.5,
			water_level: Some(-400.),
			support: -412.,
		};
		let data = encode(&Patch { owner: b.id.owner, blocks: vec![b], dunes: None, overflow: 0 });
		assert_eq!(&data[12..16], &2f32.to_le_bytes());
		assert_eq!(&data[52..56], &(-400f32).to_le_bytes());
		assert_eq!(&data[60..64], &(-412f32).to_le_bytes());
		assert!(data[STRIDE..].iter().all(|b| *b == 0));
	}
}

type CastRock = (SetItemPipeline, DrawRockCommand);
fn queue_shadows(
	pipelines: Option<Res<Pipelines>>,
	field: Option<Res<RockField>>,
	mut phases: ResMut<ViewBinnedRenderPhases<Shadow>>,
	functions: Res<DrawFunctions<Shadow>>,
	views: Query<(&ExtractedView, &LightEntity)>,
	presenters: Query<(Entity, &MainEntity), With<RockPresenter>>,
) {
	let Some(p) = pipelines else { return };
	for (view, light) in &views {
		if !matches!(light, LightEntity::Directional { .. }) {
			continue;
		}
		let Some(phase) = phases.get_mut(&view.retained_view_entity) else { continue };
		for (render, main) in &presenters {
			phase.remove(*main);
			if field.as_ref().is_none_or(|f| f.patches.is_empty()) {
				continue;
			}
			phase.add(
				ShadowBatchSetKey {
					pipeline: p.shadow,
					draw_function: functions.read().id::<CastRock>(),
					material_bind_group_index: None,
					slabs: MeshSlabs::default(),
				},
				ShadowBinKey { asset_id: AssetId::<Mesh>::default().untyped() },
				(render, *main),
				InputUniformIndex::default(),
				BinnedRenderPhaseType::NonMesh,
			);
		}
	}
}

#[cfg(test)]
#[test]
fn projected_subsets_are_nested() {
	use vegetation_shaders::wesl::lod::projected_height_px;
	let mut previous = vec![true; COUNT];
	for distance in [2., 12., 55., 220., 390.] {
		for (i, was_visible) in previous.iter_mut().enumerate() {
			let chip = i % 3 != 0;
			let diameter = if chip { 0.3 } else { 1.0 + (i % 7) as f32 };
			let px = projected_height_px(diameter, distance, 540., 1.);
			let visible = px >= if chip { 5. } else { 2. };
			assert!(!visible || *was_visible);
			*was_visible = visible;
		}
	}
	assert!(previous.iter().any(|v| *v));
	assert!(previous.iter().any(|v| !*v));
}
