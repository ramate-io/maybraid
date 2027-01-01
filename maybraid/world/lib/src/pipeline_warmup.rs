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

fn warm_world_materials(
	mut commands: Commands,
	views: Res<ViewKeyCache>,
	lights: Res<LightKeyCache>,
	materials: Res<ErasedRenderAssets<PreparedMaterial>>,
	mut started: Local<bool>,
) {
	if *started {
		return;
	}
	let Some(view) = views.values().copied().find(|key| world_view(*key)) else {
		return;
	};
	// Use the first world submission only. Missing assets can still specialize
	// on demand. Never scan the material table again during play.
	*started = true;
	let shadow = lights
		.values()
		.copied()
		.find(|key| key.contains(MeshPipelineKey::UNCLIPPED_DEPTH_ORTHO));
	let stash = stash_key();
	let triangle = MeshPipelineKey::from_primitive_topology_and_strip_index(
		PrimitiveTopology::TriangleList,
		None,
	);
	for (ty, name) in [
		(TypeId::of::<MuzzleFlameMaterial>(), "muzzle flame"),
		(TypeId::of::<RefractionWater>(), "water"),
		(TypeId::of::<StandardMaterial>(), "stash"),
	] {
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
			material_key: properties.material_key.clone(),
			type_id: ty,
		};
		commands.queue(move |world: &mut World| {
			let layout = layout_template(ty == TypeId::of::<RefractionWater>())
				.get_mesh_vertex_buffer_layout(
					&mut world.resource_mut::<MeshVertexBufferLayouts>(),
				);
			if let Err(error) = specialize(world, key.clone(), &layout, &properties) {
				warn!("Failed to warm {name} pipeline: {error}");
			}
			// StandardMaterial supplies a prepass shader. Its blended directional
			// shadow uses the light key, not the camera's tonemapping or fog.
			if is_stash {
				if let (Some(light), Some(prepass)) = (shadow, properties.prepass_specialize) {
					let bits = light
						| triangle | MeshPipelineKey::MAY_DISCARD
						| MeshPipelineKey::PREPASS_READS_MATERIAL;
					let shadow_key = ErasedMaterialPipelineKey {
						mesh_key: ErasedMeshPipelineKey::new(bits),
						..key
					};
					if let Err(error) = prepass(world, &shadow_key, &layout, &properties) {
						warn!("Failed to warm stash shadow pipeline: {error}");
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
