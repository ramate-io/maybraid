//! Retain unchanged catalog pages between views. Visibility and projected
//! error are evaluated once for all passes, including off-camera casters.
use super::*;
use bevy::{
	core_pipeline::{core_3d::Opaque3d, prepass::Opaque3dPrepass, schedule::camera_driver},
	ecs::system::{lifetimeless::SRes, SystemParamItem},
	material::labels::DrawFunctionLabel,
	pbr::*,
	render::{
		erased_render_asset::ErasedRenderAssets,
		render_phase::{
			AddRenderCommand, DrawFunctions, PhaseItem, RenderCommand, RenderCommandResult,
			SetItemPipeline, TrackedRenderPass,
		},
		renderer::{RenderContext, RenderGraph, RenderQueue},
		Render, RenderStartup, RenderSystems,
	},
};
use catalog::bytes;
use std::sync::atomic::{AtomicUsize, Ordering};

type Colour = (
	SetItemPipeline,
	SetMeshViewBindGroup<0>,
	SetMeshViewBindingArrayBindGroup<1>,
	SetMeshBindGroup<2>,
	SetMaterialBindGroup<3>,
	Indirect,
);
type Depth = (
	SetItemPipeline,
	SetPrepassViewBindGroup<0>,
	SetPrepassViewEmptyBindGroup<1>,
	SetMeshBindGroup<2>,
	SetMaterialBindGroup<3>,
	Indirect,
);
type DepthOnly = (
	SetItemPipeline,
	SetPrepassViewBindGroup<0>,
	SetPrepassViewEmptyBindGroup<1>,
	SetMeshBindGroup<2>,
	SetPrepassEmptyMaterialBindGroup<3>,
	Indirect,
);

pub fn install(app: &mut SubApp) {
	app.init_resource::<State>()
		.add_render_command::<Opaque3d, Colour>()
		.add_render_command::<Opaque3dPrepass, Depth>()
		.add_render_command::<Opaque3dPrepass, DepthOnly>()
		.add_render_command::<Shadow, Depth>()
		.add_render_command::<Shadow, DepthOnly>()
		.add_systems(RenderStartup, init)
		.add_systems(
			Render,
			route.after(RenderSystems::PrepareAssets).before(RenderSystems::Specialize),
		)
		.add_systems(RenderGraph, select.before(camera_driver))
		.add_systems(RenderGraph, report.after(camera_driver));
}

// Retain Bevy's material specialisation, bindings and phase membership.
// Install the indirect command only for our own two extension types,
// before the renderer shares the prepared properties with specializers.
fn route(
	scene: Option<Res<Scene>>,
	mut materials: ResMut<ErasedRenderAssets<PreparedMaterial>>,
	colour: Res<DrawFunctions<Opaque3d>>,
	depth: Res<DrawFunctions<Opaque3dPrepass>>,
	shadow: Res<DrawFunctions<Shadow>>,
) {
	if scene.is_none_or(|s| s.pages.is_empty()) {
		return;
	}
	let ids = [
		(MainPassOpaqueDrawFunction.intern(), colour.read().id::<Colour>()),
		(PrepassOpaqueDrawFunction.intern(), depth.read().id::<Depth>()),
		(PrepassOpaqueDepthOnlyDrawFunction.intern(), depth.read().id::<DepthOnly>()),
		(ShadowsDrawFunction.intern(), shadow.read().id::<Depth>()),
		(ShadowsDepthOnlyDrawFunction.intern(), shadow.read().id::<DepthOnly>()),
	];
	for (id, mat) in materials.iter_mut() {
		if id.type_id() != std::any::TypeId::of::<Surface>()
			&& id.type_id() != std::any::TypeId::of::<Smooth>()
		{
			continue;
		}
		if let Some(props) = Arc::get_mut(&mut mat.properties) {
			for (label, draw) in &mut props.draw_functions {
				if let Some((_, new)) = ids.iter().find(|(l, _)| l == label) {
					*draw = *new;
				}
			}
		}
	}
}

#[derive(Resource)]
struct Pipeline {
	layout: BindGroupLayoutDescriptor,
	id: CachedComputePipelineId,
	view: Buffer,
}
fn init(
	mut commands: Commands,
	assets: Res<AssetServer>,
	device: Res<RenderDevice>,
	cache: Res<PipelineCache>,
) {
	use binding_types::{
		storage_buffer_read_only_sized as input, storage_buffer_sized as output, uniform_buffer,
	};
	if device.limits().max_storage_buffers_per_shader_stage < 6 {
		return;
	}
	let layout = BindGroupLayoutDescriptor::new(
		"district selector",
		&BindGroupLayoutEntries::sequential(
			ShaderStages::COMPUTE,
			(
				uniform_buffer::<Mat4>(false),
				input(false, None),
				input(false, None),
				input(false, None),
				output(false, None),
				output(false, None),
				output(false, None),
			),
		),
	);
	let id = cache.queue_compute_pipeline(ComputePipelineDescriptor {
		label: Some("select district".into()),
		layout: vec![layout.clone()],
		shader: assets.load(concat!(
			"embedded://",
			env!("CARGO_CRATE_NAME"),
			"/quarters/lod/select.wesl"
		)),
		entry_point: Some("choose".into()),
		..default()
	});
	let view = allocate(&device, 64, BufferUsages::UNIFORM | BufferUsages::COPY_DST);
	commands.insert_resource(Pipeline { layout, id, view });
}
fn allocate(device: &RenderDevice, size: u64, usage: BufferUsages) -> Buffer {
	device.create_buffer(&BufferDescriptor {
		label: Some("quarter working set"),
		size,
		usage,
		mapped_at_creation: false,
	})
}
fn upload(device: &RenderDevice, contents: &[u8], usage: BufferUsages) -> Buffer {
	device.create_buffer_with_data(&BufferInitDescriptor {
		label: Some("quarter catalog"),
		contents,
		usage,
	})
}
struct Resident {
	page: Arc<Page>,
	group: BindGroup,
	vertices: Buffer,
	initial: Buffer,
	args: Buffer,
}
#[derive(Resource, Default)]
struct State {
	camera: Option<[Vec4; 4]>,
	submitted: [AtomicUsize; 3],
	audit: bool,
	templates: HashMap<(Form, bool), (Buffer, Buffer)>,
	pages: HashMap<Entity, Resident>,
	draws: HashMap<Entity, Vec<(Entity, usize)>>,
}
impl Resident {
	fn new(
		page: Arc<Page>,
		pipeline: &Pipeline,
		layout: &BindGroupLayout,
		device: &RenderDevice,
	) -> Self {
		let storage = BufferUsages::STORAGE;
		let input = upload(device, &bytes(page.parts.iter().flatten().copied()), storage);
		let bounds =
			upload(device, &bytes(page.bounds.iter().flatten().map(|f| f.to_bits())), storage);
		let batches = upload(
			device,
			&bytes(page.batches.iter().flat_map(|b| [b.first, b.capacity, b.coarse, 0])),
			storage,
		);
		let history = allocate(device, page.parts.len() as u64 * 4, storage);
		let capacity = page.batches.iter().map(|b| u64::from(b.capacity)).sum::<u64>();
		let vertices = allocate(device, capacity * 96, storage | BufferUsages::VERTEX);
		let initial = upload(
			device,
			&bytes(
				page.batches
					.iter()
					.chain(&page.batches)
					.flat_map(|b| [b.template.indices.len() as u32 / 4, 0, 0, 0, 0]),
			),
			BufferUsages::COPY_SRC,
		);
		let args = allocate(
			device,
			initial.size(),
			storage | BufferUsages::INDIRECT | BufferUsages::COPY_DST | BufferUsages::COPY_SRC,
		);
		let group = device.create_bind_group(
			Some("quarter page"),
			layout,
			&BindGroupEntries::sequential((
				pipeline.view.as_entire_buffer_binding(),
				input.as_entire_buffer_binding(),
				bounds.as_entire_buffer_binding(),
				batches.as_entire_buffer_binding(),
				history.as_entire_buffer_binding(),
				vertices.as_entire_buffer_binding(),
				args.as_entire_buffer_binding(),
			)),
		);
		Self { page, group, vertices, initial, args }
	}
}

fn select(
	mut context: RenderContext,
	scene: Option<Res<Scene>>,
	pipeline: Option<Res<Pipeline>>,
	cache: Res<PipelineCache>,
	device: Res<RenderDevice>,
	queue: Res<RenderQueue>,
	mut state: ResMut<State>,
) {
	let (Some(scene), Some(pipeline)) = (scene, pipeline) else { return };
	if scene.pages.is_empty() {
		if !state.pages.is_empty() {
			*state = State::default();
		}
		return;
	}
	let Some(compute) = cache.get_compute_pipeline(pipeline.id) else { return };
	let changed = scene.pages.len() != state.pages.len()
		|| scene
			.pages
			.iter()
			.any(|(id, p)| state.pages.get(id).is_none_or(|old| !Arc::ptr_eq(p, &old.page)));
	if !changed && state.camera == Some(scene.camera) {
		return;
	}
	let mut uploaded = 64;
	state.audit = std::env::var_os("MAYBRAID_QUARTER_AUDIT").is_some();
	if changed {
		state
			.pages
			.retain(|id, old| scene.pages.get(id).is_some_and(|p| Arc::ptr_eq(p, &old.page)));
		state.draws.clear();
		for (&id, page) in &scene.pages {
			for (i, b) in page.batches.iter().enumerate() {
				state.draws.entry(b.owner).or_default().push((id, i));
				state.templates.entry(b.form).or_insert_with(|| {
					uploaded += b.template.vertices.len() + b.template.indices.len();
					(
						upload(&device, &b.template.vertices, BufferUsages::VERTEX),
						upload(&device, &b.template.indices, BufferUsages::INDEX),
					)
				});
			}
			state.pages.entry(id).or_insert_with(|| {
				uploaded +=
					page.parts.len() * 48 + page.bounds.len() * 32 + page.batches.len() * 56;
				Resident::new(
					page.clone(),
					&pipeline,
					&cache.get_bind_group_layout(&pipeline.layout),
					&device,
				)
			});
		}
	}
	queue.write_buffer(
		&pipeline.view,
		0,
		&bytes(scene.camera.iter().flat_map(|v| v.to_array().map(f32::to_bits))),
	);
	state.camera = Some(scene.camera);
	let encoder = context.command_encoder();
	for page in state.pages.values() {
		encoder.copy_buffer_to_buffer(&page.initial, 0, &page.args, 0, page.args.size());
	}
	{
		let mut pass = encoder.begin_compute_pass(&ComputePassDescriptor {
			label: Some("quarter selection"),
			..default()
		});
		pass.set_pipeline(compute);
		for page in state.pages.values() {
			pass.set_bind_group(0, &*page.group, &[]);
			pass.dispatch_workgroups((page.page.parts.len() as u32).div_ceil(64), 1, 1);
		}
	}
	if state.audit {
		let size = state.pages.values().map(|p| p.args.size()).sum::<u64>();
		let read = allocate(&device, size, BufferUsages::MAP_READ | BufferUsages::COPY_DST);
		let mut offset = 0;
		for p in state.pages.values() {
			encoder.copy_buffer_to_buffer(&p.args, 0, &read, offset, p.args.size());
			offset += p.args.size();
		}
		let name = scene.shot;
		let copy = read.clone();
		let resident = state.pages.values().map(|p| p.page.parts.len()).sum::<usize>();
		let templates = state.templates.values().map(|(v, i)| v.size() + i.size()).sum::<u64>();
		let pages = state
			.pages
			.values()
			.map(|p| {
				p.page.parts.len() as u64 * 52
					+ p.page.bounds.len() as u64 * 32
					+ p.page.batches.len() as u64 * 16
					+ p.vertices.size()
					+ p.args.size() * 2
			})
			.sum::<u64>();
		let lengths = state.pages.values().map(|p| p.page.batches.len()).collect::<Vec<_>>();
		let audit = move |result: Result<(), BufferAsyncError>| {
			if result.is_err() {
				return;
			}
			let Ok(data) = copy.slice(..).get_mapped_range() else { return };
			let mut draws = data.chunks_exact(20);
			let mut counts = [[0u64; 3]; 2];
			for len in lengths {
				for pass in &mut counts {
					for draw in draws.by_ref().take(len) {
						let word = |i| {
							u32::from_le_bytes([draw[i], draw[i + 1], draw[i + 2], draw[i + 3]])
								as u64
						};
						let n = word(4);
						pass[0] += n;
						pass[1] += n * word(0) / 3;
						pass[2] += u64::from(n != 0);
					}
				}
			}
			eprintln!("LOD {name} resident={resident} uploaded={uploaded} pages={pages} templates={templates} commands={} camera={:?} shadow={:?}",size/40,counts[0],counts[1]);
		};
		encoder.map_buffer_on_submit(&read, MapMode::Read, .., audit);
	}
}

fn report(scene: Option<Res<Scene>>, state: Res<State>) {
	if let Some(scene) = scene.filter(|s| s.sample) {
		let counts = state.submitted.each_ref().map(|n| n.swap(0, Ordering::Relaxed));
		eprintln!(
			"DRAW {} colour={} depth={} shadow={}",
			scene.shot, counts[0], counts[1], counts[2]
		);
	} else if state.audit {
		for n in &state.submitted {
			n.store(0, Ordering::Relaxed);
		}
	}
}

struct Indirect;
impl<P: PhaseItem> RenderCommand<P> for Indirect {
	type Param = SRes<State>;
	type ViewQuery = Option<&'static bevy::camera::primitives::Frustum>;
	type ItemQuery = ();
	fn render<'w>(
		item: &P,
		frustum: Option<&bevy::camera::primitives::Frustum>,
		_: Option<()>,
		state: SystemParamItem<'w, '_, Self::Param>,
		pass: &mut TrackedRenderPass<'w>,
	) -> RenderCommandResult {
		let state = state.into_inner();
		let Some(draws) = state.draws.get(&item.main_entity().id()) else {
			return RenderCommandResult::Skip;
		};
		let shadow = std::any::TypeId::of::<P>() == std::any::TypeId::of::<Shadow>();
		let mut submitted = 0;
		for &(id, i) in draws {
			let page = &state.pages[&id];
			let batch = &page.page.batches[i];
			if state.camera.is_some_and(|camera| !batch.in_range(camera[0].truncate())) {
				continue;
			}
			if let Some(view) = frustum {
				// Keep off-camera casters on the light's near side.
				if !view.intersects_obb(
					&batch.envelope,
					&bevy::math::Affine3A::IDENTITY,
					!shadow,
					true,
				) {
					continue;
				}
			}
			submitted += 1;
			let (vertices, indices) = &state.templates[&batch.form];
			pass.set_vertex_buffer(0, vertices.slice(..));
			pass.set_index_buffer(indices.slice(..), IndexFormat::Uint32);
			pass.set_vertex_buffer(
				1,
				page.vertices.slice(
					u64::from(batch.first) * 48
						+ if shadow { page.vertices.size() / 2 } else { 0 }..,
				),
			);
			pass.draw_indexed_indirect(
				&page.args,
				i as u64 * 20 + if shadow { page.args.size() / 2 } else { 0 },
			);
		}
		if state.audit {
			let index = if shadow {
				2
			} else if std::any::TypeId::of::<P>() == std::any::TypeId::of::<Opaque3d>() {
				0
			} else {
				1
			};
			state.submitted[index].fetch_add(submitted, Ordering::Relaxed);
		}
		RenderCommandResult::Success
	}
}
