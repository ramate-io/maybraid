//! macOS builds pipelines synchronously. Specialize expensive first-use
//! variants alongside the initial world view, before a camera turn, shot or loot
//! drop can trigger compilation. The loading backdrop itself only has a 2D camera.
use std::any::TypeId;

use bevy::material::key::{ErasedMaterialKey, ErasedMaterialPipelineKey, ErasedMeshPipelineKey};
use bevy::mesh::{MeshVertexBufferLayouts, PrimitiveTopology};
use bevy::pbr::{
	alpha_mode_pipeline_key, LightKeyCache, MeshPipelineKey, PreparedMaterial, StandardMaterialKey,
	ViewKeyCache,
};
use bevy::prelude::*;
use bevy::render::erased_render_asset::ErasedRenderAssets;
use bevy::render::{Render, RenderApp, RenderSystems};
use firearms::muzzle_flame::MuzzleFlameMaterial;
use terrain_shaders::{
	RefractionWater, ATTRIBUTE_WATER_BODY, ATTRIBUTE_WATER_FLOW, ATTRIBUTE_WATER_REST,
};

pub(super) fn configure(app: &mut App) {
	if let Some(render) = app.get_sub_app_mut(RenderApp) {
		render.add_systems(Render, warm_world_materials.in_set(RenderSystems::PrepareViews));
	}
}

// Use the live view key, including fog, tonemapping and shadow filtering.
// Reject menu, UI and light views.
fn world_view(key: MeshPipelineKey) -> bool {
	key.intersection(MeshPipelineKey::VIEW_PROJECTION_RESERVED_BITS)
		== MeshPipelineKey::VIEW_PROJECTION_PERSPECTIVE
		&& key.contains(MeshPipelineKey::DEPTH_PREPASS | MeshPipelineKey::DISTANCE_FOG)
		&& key.msaa_samples() == 1
}

// Only the vertex layout is interned. No mesh assets, GPU buffers, entities
// or draw commands are created. Match the cone, stash UI and WaterMesh lattice.
fn layout_template(water: bool) -> Mesh {
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, default())
		.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, Vec::<[f32; 3]>::new())
		.with_inserted_attribute(Mesh::ATTRIBUTE_NORMAL, Vec::<[f32; 3]>::new())
		.with_inserted_attribute(Mesh::ATTRIBUTE_UV_0, Vec::<[f32; 2]>::new());
	if water {
		mesh.insert_attribute(ATTRIBUTE_WATER_REST, Vec::<[f32; 4]>::new());
		mesh.insert_attribute(ATTRIBUTE_WATER_FLOW, Vec::<[f32; 4]>::new());
		mesh.insert_attribute(ATTRIBUTE_WATER_BODY, Vec::<f32>::new());
	}
	mesh
}

// The stash halo and prompt use the same two-sided, blended material key.
// Avoid warming unrelated StandardMaterial variants from the asset table.
fn stash_key() -> ErasedMaterialKey {
	let material = StandardMaterial {
		alpha_mode: AlphaMode::Blend,
		cull_mode: None,
		unlit: true,
		..default()
	};
	ErasedMaterialKey::new(StandardMaterialKey::from(&material))
}

// A screenshot can switch the world from the window to an offscreen target.
// The pipeline cache distinguishes RGBA from BGRA, even at the same resolution.
#[derive(Default)]
struct WarmedTargets(Vec<bevy::render::render_resource::TextureFormat>);

impl WarmedTargets {
	fn begin(&mut self, view: MeshPipelineKey) -> bool {
		let format = view.target_format();
		if self.0.contains(&format) {
			return false;
		}
		self.0.push(format);
		true
	}
}

fn patch_layout_template() -> Mesh {
	let mut mesh = layout_template(false);
	mesh.remove_attribute(Mesh::ATTRIBUTE_UV_0);
	mesh.insert_attribute(Mesh::ATTRIBUTE_COLOR, Vec::<[f32; 4]>::new());
	mesh
}

fn warm_world_materials(
	mut commands: Commands,
	views: Res<ViewKeyCache>,
	lights: Res<LightKeyCache>,
	materials: Res<ErasedRenderAssets<PreparedMaterial>>,
	mut warmed: Local<WarmedTargets>,
) {
	let Some(view) = views.values().copied().find(|key| world_view(*key)) else {
		return;
	};
	// Only scan prepared materials once per target format. Missing assets
	// still specialize on demand when a district first appears.
	if !warmed.begin(view) {
		return;
	}
	let shadow = lights
		.values()
		.copied()
		.find(|key| key.contains(MeshPipelineKey::UNCLIPPED_DEPTH_ORTHO));
	let stash = stash_key();

	let triangle = MeshPipelineKey::from_primitive_topology_and_strip_index(
		PrimitiveTopology::TriangleList,
		None,
	);
	for (ty, name, patch) in [
		(TypeId::of::<MuzzleFlameMaterial>(), "muzzle flame", None),
		(TypeId::of::<RefractionWater>(), "water", None),
		(TypeId::of::<StandardMaterial>(), "stash", None),
	]
	.into_iter()
	.chain(crate::quarters::lod::porcelain_variant().map(|(ty, key)| (ty, "porcelain", Some(key))))
	{
		let is_patch = patch.is_some();
		let is_stash = ty == TypeId::of::<StandardMaterial>();
		let Some((_, material)) = materials.iter().find(|(id, m)| {
			id.type_id() == ty
				&& (!is_stash
					|| (m.properties.alpha_mode == AlphaMode::Blend
						&& m.properties.material_key == stash))
		}) else {
			continue;
		};
		let properties = material.properties.clone();
		let Some(specialize) = properties.base_specialize else { continue };
		// Mirror Bevy's specialize_material_meshes for a static triangle list.
		let mesh_key = view
			| triangle
			| properties.mesh_pipeline_key_bits.downcast::<MeshPipelineKey>()
			| alpha_mode_pipeline_key(properties.alpha_mode, &Msaa::Off);
		let key = ErasedMaterialPipelineKey {
			mesh_key: ErasedMeshPipelineKey::new(mesh_key),
			// The existing opaque patch supplies the shader and draw functions.
			// Specialize it with the porcelain clearcoat and diffuse transmission.
			material_key: patch.unwrap_or_else(|| properties.material_key.clone()),
			type_id: ty,
		};
		commands.queue(move |world: &mut World| {
			let mesh = if is_patch {
				patch_layout_template()
			} else {
				layout_template(ty == TypeId::of::<RefractionWater>())
			};
			let layout = mesh.get_mesh_vertex_buffer_layout(
				&mut world.resource_mut::<MeshVertexBufferLayouts>(),
			);
			if let Err(error) = specialize(world, key.clone(), &layout, &properties) {
				warn!("Failed to warm {name} pipeline: {error}");
			}
			// Both custom prepass shaders read the material. The blended
			// stash only casts shadows, while opaque porcelain also writes depth.
			if let Some(prepass) = properties.prepass_specialize {
				let depth = is_patch.then_some(MeshPipelineKey::DEPTH_PREPASS);
				let light = shadow.filter(|_| is_stash || is_patch);
				for view_bits in depth.into_iter().chain(light) {
					let mut bits = view_bits | triangle | MeshPipelineKey::PREPASS_READS_MATERIAL;
					if is_stash {
						bits |= MeshPipelineKey::MAY_DISCARD;
					}
					let pass_key = ErasedMaterialPipelineKey {
						mesh_key: ErasedMeshPipelineKey::new(bits),
						..key.clone()
					};
					if let Err(error) = prepass(world, &pass_key, &layout, &properties) {
						warn!("Failed to warm {name} prepass pipeline: {error}");
					}
				}
			}
		});
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn warm_each_world_target_format_once() {
		use bevy::render::render_resource::TextureFormat;
		let mut warmed = WarmedTargets::default();
		let window = MeshPipelineKey::from_target_format(TextureFormat::Rgba8UnormSrgb);
		let image = MeshPipelineKey::from_target_format(TextureFormat::Bgra8UnormSrgb);
		assert!(warmed.begin(window));
		assert!(!warmed.begin(window | MeshPipelineKey::DISTANCE_FOG));
		assert!(warmed.begin(image));
		assert!(!warmed.begin(window));
	}

	#[test]
	fn porcelain_uses_the_district_proxy_layout() {
		let mut layouts = MeshVertexBufferLayouts::default();
		let mut proxy = Mesh::from(Cuboid::default());
		proxy.remove_attribute(Mesh::ATTRIBUTE_UV_0);
		proxy.insert_attribute(Mesh::ATTRIBUTE_COLOR, vec![[1.; 4]; proxy.count_vertices()]);
		let patch = patch_layout_template();
		assert_eq!(patch.count_vertices(), 0);
		assert_eq!(
			patch.get_mesh_vertex_buffer_layout(&mut layouts),
			proxy.get_mesh_vertex_buffer_layout(&mut layouts)
		);
		assert!(crate::quarters::lod::porcelain_variant().is_some());
	}

	#[test]
	fn warmup_requires_a_single_sample_world_view() {
		let world = MeshPipelineKey::VIEW_PROJECTION_PERSPECTIVE
			| MeshPipelineKey::DEPTH_PREPASS
			| MeshPipelineKey::DISTANCE_FOG;
		assert!(world_view(world | MeshPipelineKey::VIEW_TRANSMISSION_TEXTURE));
		assert!(!world_view(world | MeshPipelineKey::from_msaa_samples(4)));
		assert!(!world_view(world - MeshPipelineKey::DEPTH_PREPASS));
		assert!(!world_view(world - MeshPipelineKey::DISTANCE_FOG));
		assert!(!world_view(
			(world - MeshPipelineKey::VIEW_PROJECTION_PERSPECTIVE)
				| MeshPipelineKey::VIEW_PROJECTION_ORTHOGRAPHIC
		));
	}

	#[test]
	fn templates_match_world_mesh_inputs_without_geometry() {
		let mut layouts = MeshVertexBufferLayouts::default();
		let flame = layout_template(false);
		let water = layout_template(true);
		assert_eq!(flame.count_vertices(), 0);
		assert_eq!(water.count_vertices(), 0);
		let cone = Cone::new(1., 1.).mesh().resolution(12).build();
		let common = flame.get_mesh_vertex_buffer_layout(&mut layouts);
		for mesh in [cone, Mesh::from(Annulus::new(0.2, 0.4)), Mesh::from(Rectangle::new(1., 1.))] {
			assert_eq!(common, mesh.get_mesh_vertex_buffer_layout(&mut layouts));
		}
		let layout = water.get_mesh_vertex_buffer_layout(&mut layouts);
		let input = layout
			.0
			.get_layout(&[
				Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
				ATTRIBUTE_WATER_REST.at_shader_location(3),
				ATTRIBUTE_WATER_FLOW.at_shader_location(4),
				ATTRIBUTE_WATER_BODY.at_shader_location(5),
			])
			.unwrap();
		assert_eq!(input.array_stride, 68);
		assert_eq!(input.attributes.iter().map(|a| a.offset).collect::<Vec<_>>(), [0, 32, 48, 64]);
	}
}
