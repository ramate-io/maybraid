//! A quarter owns one static page plus the current storey working set.
//! Only material owners and point lights live in the scene hierarchy.
use super::*;
use bevy::{
	asset::embedded_asset,
	camera::{primitives::Aabb, visibility::NoAutoAabb},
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
#[cfg(target_os = "macos")]
use {bevy::material::key::ErasedMaterialKey, std::any::TypeId};
#[path = "lod/catalog.rs"]
mod catalog;
#[path = "lod/gpu.rs"]
mod gpu;
use catalog::{Page, Templates};

#[derive(Asset, AsBindGroup, TypePath, Clone, Default)]
pub(super) struct Patch {}
pub(super) type Surface = ExtendedMaterial<UrbanSurfaceMaterial, Patch>;
pub(super) type Smooth = ExtendedMaterial<StandardMaterial, Patch>;

// The tint is a uniform. Only the finish affects specialization.
#[cfg(target_os = "macos")]
pub(crate) fn porcelain_variant() -> Option<(TypeId, ErasedMaterialKey)> {
	let props = smooth_finish(Finish::Porcelain)?;
	let base = smooth_material(Finish::Porcelain, Color::WHITE, props);
	let data = Smooth { base, ..default() }.bind_group_data();
	Some((TypeId::of::<Smooth>(), ErasedMaterialKey::new(data)))
}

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
			(super::stairs::drive, super::residents::amble)
				.in_set(player::MotorRequestStage::Standard)
				.after(movement_realization::MovementRealizationSystems::Unstick)
				.before(player::PlayerSystems::Body),
		);
		app.add_systems(
			Update,
			(super::residents::street_support, super::stairs::bind)
				.after(mob_scenes::MobSceneSystems::Fulfill)
				.before(mob_scenes::MobSceneSystems::Surface),
		);
		if std::env::var_os("MAYBRAID_HCSG_QUARTER").is_some() {
			app.add_systems(Last, super::residents::audit);
		}
		let trace_pipelines = std::env::var_os("MAYBRAID_QUARTER_PIPELINES").is_some();
		if trace_pipelines {
			app.add_systems(Last, trace_first_drop);
		}
		if let Some(render) = app.get_sub_app_mut(RenderApp) {
			gpu::install(render);
			if trace_pipelines {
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
	envelopes: HashMap<Entity, Aabb>,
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
				| QuarterKind::Housing(_)
				| QuarterKind::SpireCourt(_)
				| QuarterKind::HangingCloisters(_)
				| QuarterKind::Garth(_)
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
fn local_envelope(world: Aabb, site: Transform) -> Aabb {
	let inverse = site.compute_affine().inverse();
	Aabb {
		center: inverse.transform_point3a(world.center),
		half_extents: inverse.matrix3.abs() * world.half_extents + bevy::math::Vec3A::splat(0.04),
	}
}

fn extend_owner(bounds: &mut HashMap<Entity, Aabb>, owner: Entity, next: Aabb) -> bool {
	let Some(current) = bounds.get_mut(&owner) else {
		bounds.insert(owner, next);
		return true;
	};
	let lo = current.center - current.half_extents;
	let hi = current.center + current.half_extents;
	let min = lo.min(next.center - next.half_extents);
	let max = hi.max(next.center + next.half_extents);
	if min == lo && max == hi {
		return false;
	}
	*current = Aabb::from_min_max(min.into(), max.into());
	true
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
					NoAutoAabb,
				));
				if let Some(props) = smooth_finish(part.finish_kind()) {
					let base = super::smooth_material(part.finish_kind(), rgb(part.finish), props);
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
		// Bevy sees a unit proxy, but its material can draw many batches and
		// floors. Cull the union before queueing a shadow or prepass draw.
		// Grow it monotonically across room swaps to keep shared owners valid.
		let mut changed = std::collections::HashSet::new();
		for batch in &page.batches {
			let next = local_envelope(batch.envelope, site);
			if extend_owner(&mut catalog.envelopes, batch.owner, next) {
				changed.insert(batch.owner);
			}
		}
		for entity in changed {
			commands.entity(entity).insert(catalog.envelopes[&entity]);
		}
		page.to_world_bounds(site);
		self.scene.pages.insert(owner, Arc::new(page));
	}
}

#[cfg(test)]
#[path = "lod/tests.rs"]
mod tests;

// Correlate the first visible loot mesh with queue events in a diagnostic walk.
// ViewVisibility includes shadow views, which may precede the camera draw.
fn trace_first_drop(
	drops: Query<
		(&ViewVisibility, &crate::stash::StashPolicy),
		(With<crate::stash::WorldStash>, With<Mesh3d>),
	>,
	mut seen: Local<bool>,
) {
	if !*seen && drops.iter().any(|(visible, policy)| !policy.persist && visible.get()) {
		*seen = true;
		let now = std::time::SystemTime::now()
			.duration_since(std::time::UNIX_EPOCH)
			.unwrap()
			.as_secs_f64();
		eprintln!("FIRST_DROP {now:.6}");
	}
}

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
