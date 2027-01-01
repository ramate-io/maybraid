//! A quarter owns one static page plus the current storey working set.
//! Only material owners and point lights live in the scene hierarchy.
use super::*;
use bevy::{
	asset::embedded_asset,
	camera::visibility::NoFrustumCulling,
	mesh::{MeshVertexBufferLayoutRef, VertexAttributeValues, VertexBufferLayout},
	pbr::{ExtendedMaterial, MaterialExtension, MaterialExtensionKey, MaterialExtensionPipeline},
	render::{
		batching::NoAutomaticBatching,
		extract_resource::{ExtractResource, ExtractResourcePlugin},
		render_resource::*,
		renderer::{RenderAdapter, RenderDevice},
		RenderApp,
	},
	shader::ShaderRef,
};
use std::sync::Arc;
use urbanization_developments::quarters::{Detail, Instance};
#[path = "lod/catalog.rs"]
mod catalog;
#[path = "lod/gpu.rs"]
mod gpu;
use catalog::{Page, Templates};

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub(super) struct Patch {}
pub(super) type Surface = ExtendedMaterial<UrbanSurfaceMaterial, Patch>;
pub(super) type Smooth = ExtendedMaterial<StandardMaterial, Patch>;

impl MaterialExtension for Patch {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/quarters/lod/vertex.wesl").into()
	}
	fn prepass_vertex_shader() -> ShaderRef {
		Self::vertex_shader()
	}
	fn specialize(
		_: &MaterialExtensionPipeline,
		desc: &mut RenderPipelineDescriptor,
		_: &MeshVertexBufferLayoutRef,
		_: MaterialExtensionKey<Self>,
	) -> Result<(), SpecializedMeshPipelineError> {
		let attribute =
			|shader_location, offset, format| VertexAttribute { shader_location, offset, format };
		let three = VertexFormat::Float32x3;
		let four = VertexFormat::Float32x4;
		desc.vertex.buffers = vec![
			VertexBufferLayout {
				array_stride: 40,
				step_mode: VertexStepMode::Vertex,
				attributes: vec![
					attribute(0, 0, three),
					attribute(1, 12, three),
					attribute(2, 24, four),
				],
			},
			VertexBufferLayout {
				array_stride: 48,
				step_mode: VertexStepMode::Instance,
				attributes: vec![
					attribute(3, 0, three),
					attribute(4, 16, three),
					attribute(5, 32, four),
				],
			},
		];
		if let Some(fragment) = &mut desc.fragment {
			fragment.shader_defs.push("QUARTER_PATCH".into());
		}
		Ok(())
	}
}

pub(crate) struct DistrictPlugin;
impl Plugin for DistrictPlugin {
	fn build(&self, app: &mut App) {
		embedded_asset!(app, "src", "lod/vertex.wesl");
		embedded_asset!(app, "src", "lod/select.wesl");
		app.init_resource::<Scene>().add_plugins((
			MaterialPlugin::<Surface>::default(),
			MaterialPlugin::<Smooth>::default(),
			ExtractResourcePlugin::<Scene>::default(),
		));
		app.add_systems(PostUpdate, super::stream.after(TransformSystems::Propagate));
		app.add_systems(
			Update,
			super::residents::street_support
				.after(mob_scenes::MobSceneSystems::Fulfill)
				.before(mob_scenes::MobSceneSystems::Surface),
		);
		if std::env::var_os("MAYBRAID_HCSG_QUARTER").is_some() {
			app.add_systems(Last, super::residents::audit);
		}
		let prime = cfg!(target_os = "macos")
			&& std::env::var_os("MAYBRAID_QUARTER_ROUTE").is_some()
			&& std::env::var_os("MAYBRAID_QUARTER_NO_PRIME").is_none();
		if prime {
			let handle = app
				.world_mut()
				.resource_mut::<Assets<character_shaders::ClothingShaderMaterial>>()
				.add(character_shaders::ClothingShaderMaterial::default());
			app.insert_resource(WarmClothing(handle));
		}
		if let Some(render) = app.get_sub_app_mut(RenderApp) {
			if prime {
				use bevy::render::{Render, RenderSystems};
				render.add_systems(Render, warm_clothing.in_set(RenderSystems::PrepareViews));
			}
			gpu::install(render);
			if std::env::var_os("MAYBRAID_QUARTER_PIPELINES").is_some() {
				use bevy::render::{Render, RenderSystems};
				render.add_systems(
					Render,
					measure_queue.after(RenderSystems::Prepare).before(RenderSystems::Render),
				);
			}
		}
	}
}

#[derive(Resource, Default, Clone, ExtractResource)]
#[extract_app(RenderApp)]
pub struct Scene {
	pub preview: bool,
	pub pages: HashMap<Entity, Arc<Page>>,
	pub camera: [Vec4; 4],
	pub sample: bool,
	pub shot: &'static str,
}
#[derive(Default)]
pub struct Catalog {
	templates: Templates,
	finishes: HashMap<(u32, bool), Entity>,
	proxy: Option<Handle<Mesh>>,
	pub enabled: bool,
}
impl Catalog {
	pub fn owners(&self) -> usize {
		self.finishes.len()
	}

	pub fn enable(&mut self, adapter: &RenderAdapter, device: &RenderDevice, kind: QuarterKind) {
		self.enabled = matches!(
			kind,
			QuarterKind::BlackWeir
				| QuarterKind::PalmCourt
				| QuarterKind::LoomGate
				| QuarterKind::Exchange
				| QuarterKind::Fold
				| QuarterKind::Raincourt
				| QuarterKind::Choir
				| QuarterKind::Meridian
				| QuarterKind::Eclipse
				| QuarterKind::Sanctuary
				| QuarterKind::Halles
				| QuarterKind::Bourse
				| QuarterKind::IronHall
				| QuarterKind::OldCity
		) && std::env::var_os("MAYBRAID_QUARTER_REFERENCE").is_none()
			&& adapter
				.get_downlevel_capabilities()
				.flags
				.contains(DownlevelFlags::INDIRECT_EXECUTION | DownlevelFlags::COMPUTE_SHADERS)
			&& device.limits().max_storage_buffers_per_shader_stage >= 6;
	}
}
impl Scene {
	pub fn view(&mut self, view: View, size: UVec2) {
		let focal = size.y as f32 * 0.5 / (view.fov * 0.5).tan();
		let tangent = size.as_vec2() / (2. * focal);
		let forward = (view.target - view.eye).normalize();
		let right = forward.cross(Vec3::Y).normalize();
		let up = right.cross(forward);
		self.camera = [
			view.eye.extend(focal),
			right.extend(tangent.x),
			up.extend(tangent.y),
			forward.extend(0.),
		];
		self.shot = view.name;
	}

	pub fn remove(&mut self, entity: Entity) {
		self.pages.remove(&entity);
	}
}
impl Kit<'_> {
	pub(super) fn add_page(
		&mut self,
		commands: &mut Commands,
		site: Transform,
		q: &Quarter,
		owner: Entity,
		palette: &mut Palette,
	) {
		// A room containing only lights has no storage bindings.
		if q.parts.is_empty() {
			return;
		}
		let Some(root) = palette.root else { return };
		let catalog = &mut palette.catalog;
		let proxy = catalog.proxy.get_or_insert_with(|| {
			let mut m = Mesh::from(Cuboid::default());
			m.remove_attribute(Mesh::ATTRIBUTE_UV_0);
			m.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.; 4]; m.count_vertices()]);
			self.meshes.add(m)
		});
		let mut page = Page::new(q, &mut catalog.templates, site, |part| {
			let upright = super::upright(part);
			*catalog.finishes.entry((part.finish, upright)).or_insert_with(|| {
				let mut entity = commands.spawn((
					ChildOf(root),
					Mesh3d(proxy.clone()),
					NoAutomaticBatching,
					NoFrustumCulling,
				));
				if let Some(props) = smooth_finish(part.finish_kind()) {
					let base = super::smooth_material(part, props);
					entity.insert(MeshMaterial3d(
						self.patch_smooth.add(Smooth { base, ..default() }),
					));
				} else {
					let base = super::surface_material(part, upright, site, &palette.field);
					entity.insert(MeshMaterial3d(
						self.patch_surfaces.add(Surface { base, ..default() }),
					));
				}
				entity.id()
			})
		});
		page.to_world_bounds(site);
		self.scene.pages.insert(owner, Arc::new(page));
	}
}

#[cfg(test)]
#[path = "lod/tests.rs"]
mod tests;

// Diagnostic only. Drain the normal synchronous queue immediately before
// Bevy does so we can distinguish compilation from a page update or GPU wait.
fn measure_queue(mut cache: ResMut<PipelineCache>, mut frame: Local<usize>) {
	use bevy::material::descriptor::PipelineDescriptor::*;
	*frame += 1;
	let first = cache.pipelines().count();
	let start = std::time::Instant::now();
	cache.process_queue();
	let ms = start.elapsed().as_secs_f64() * 1000.;
	if ms > 1. || cache.pipelines().count() != first {
		let now = std::time::SystemTime::now()
			.duration_since(std::time::UNIX_EPOCH)
			.unwrap()
			.as_secs_f64();
		eprintln!(
			"PIPELINES {} {now:.6} {ms:.3} new={}",
			*frame,
			cache.pipelines().count() - first
		);
		for p in cache.pipelines().skip(first) {
			match &p.descriptor {
				RenderPipelineDescriptor(desc) => eprintln!(
					"PIPE {:?} vert={:?} frag={:?} defs={:?}",
					desc.label,
					desc.vertex.shader,
					desc.fragment.as_ref().map(|f| &f.shader),
					desc.vertex.shader_defs
				),
				ComputePipelineDescriptor(desc) => eprintln!("PIPE {:?}", desc.label),
				MeshPipelineDescriptor(desc) => eprintln!("PIPE {:?}", desc.label),
			}
		}
	}
}

// The clothing library can stream in after the first visible character.
// Keep one material prepared, without introducing geometry into the world.
#[derive(Resource)]
struct WarmClothing(#[allow(dead_code)] Handle<character_shaders::ClothingShaderMaterial>);

fn clothing_layout(uv: bool, skin: bool) -> Mesh {
	let mut mesh = Mesh::new(bevy::mesh::PrimitiveTopology::TriangleList, default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new())
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, Vec::<[f32; 3]>::new());
	if uv {
		mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, Vec::<[f32; 2]>::new());
	}
	if skin {
		mesh.insert_attribute(
			Mesh::ATTRIBUTE_JOINT_INDEX,
			VertexAttributeValues::Uint16x4(Vec::new()),
		);
		mesh.insert_attribute(Mesh::ATTRIBUTE_JOINT_WEIGHT, Vec::<[f32; 4]>::new());
	}
	mesh
}

// Specialize the four opaque clothing layouts and their directional shadow
// variants using the real world view keys, as in world::pipeline_warmup.
fn warm_clothing(
	mut commands: Commands,
	views: Res<bevy::pbr::ViewKeyCache>,
	lights: Res<bevy::pbr::LightKeyCache>,
	materials: Res<
		bevy::render::erased_render_asset::ErasedRenderAssets<bevy::pbr::PreparedMaterial>,
	>,
	mut done: Local<bool>,
) {
	use bevy::{
		material::key::{ErasedMaterialPipelineKey, ErasedMeshPipelineKey},
		pbr::MeshPipelineKey as Key,
	};
	if *done {
		return;
	}
	let Some(view) = views.values().copied().find(|k| {
		k.contains(Key::DISTANCE_FOG | Key::DEPTH_PREPASS)
			&& k.intersection(Key::VIEW_PROJECTION_RESERVED_BITS)
				== Key::VIEW_PROJECTION_PERSPECTIVE
	}) else {
		return;
	};
	let Some(light) = lights.values().copied().find(|k| k.contains(Key::UNCLIPPED_DEPTH_ORTHO))
	else {
		return;
	};
	let ty = std::any::TypeId::of::<character_shaders::ClothingShaderMaterial>();
	let Some((_, material)) = materials.iter().find(|(id, _)| id.type_id() == ty) else { return };
	let props = material.properties.clone();
	let (Some(base), Some(shadow)) = (props.base_specialize, props.prepass_specialize) else {
		return;
	};
	let triangle = Key::from_primitive_topology_and_strip_index(
		bevy::mesh::PrimitiveTopology::TriangleList,
		None,
	);
	let forward = view | triangle | props.mesh_pipeline_key_bits.downcast::<Key>();
	let depth = light | triangle;
	*done = true;
	commands.queue(move |world: &mut World| {
		let key = |bits: Key| ErasedMaterialPipelineKey {
			mesh_key: ErasedMeshPipelineKey::new(bits),
			material_key: props.material_key.clone(),
			type_id: ty,
		};
		for uv in [false, true] {
			for skin in [false, true] {
				let layout = clothing_layout(uv, skin).get_mesh_vertex_buffer_layout(
					&mut world.resource_mut::<bevy::mesh::MeshVertexBufferLayouts>(),
				);
				if let Err(e) = base(world, key(forward), &layout, &props) {
					warn!("Clothing warmup failed {e}");
				}
				if let Err(e) = shadow(world, &key(depth), &layout, &props) {
					warn!("Clothing shadow warmup failed {e}");
				}
			}
		}
		eprintln!("Prepared clothing layouts");
	});
}
