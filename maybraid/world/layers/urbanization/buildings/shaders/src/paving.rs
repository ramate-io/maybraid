//! A regular patch needs one transform, not a transform buffer per brick.
//! The mesh and material are shared across spans. The owner entity's generation
//! protects the instance id, and Bevy updates its binned input on pose changes.
//! The undeformed unit cube is a conservative bound for every vertex.
use crate::{UrbanSurfaceMaterial, UrbanSurfaceUniform};
use bevy::{
	asset::embedded_asset,
	mesh::{MeshMergeError, MeshVertexBufferLayoutRef},
	pbr::{MaterialPipeline, MaterialPipelineKey},
	prelude::*,
	reflect::TypePath,
	render::render_resource::{
		AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError,
	},
	shader::ShaderRef,
};

pub struct PavingPlugin;
impl Plugin for PavingPlugin {
	fn build(&self, app: &mut App) {
		embedded_asset!(app, "paving.wesl");
		app.add_plugins(MaterialPlugin::<PavingMaterial>::default());
	}
}

#[derive(Asset, TypePath, AsBindGroup, Debug, Clone)]
pub struct PavingMaterial {
	#[uniform(0)]
	pub params: UrbanSurfaceUniform,
}

impl Material for PavingMaterial {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/paving.wesl").into()
	}

	fn prepass_vertex_shader() -> ShaderRef {
		Self::vertex_shader()
	}

	fn fragment_shader() -> ShaderRef {
		UrbanSurfaceMaterial::fragment_shader()
	}

	fn specialize(
		_: &MaterialPipeline,
		descriptor: &mut RenderPipelineDescriptor,
		_: &MeshVertexBufferLayoutRef,
		_: MaterialPipelineKey<Self>,
	) -> Result<(), SpecializedMeshPipelineError> {
		if let Some(fragment) = &mut descriptor.fragment {
			world_surface::specialize(&mut fragment.shader_defs);
		}
		Ok(())
	}
}

/// Row/column handles within a patch, also used for the CPU parity path.
/// The transform maps the unit cube to the whole graded span.
#[derive(Clone, Copy, Debug)]
pub struct PavingPatch(pub Transform);

impl PavingPatch {
	pub const SIDE: u32 = 10;

	/// One fixed topology per device. UV0 stores the lattice address, including
	/// in the shadow pass, independent of Bevy's packed vertex-buffer offsets.
	pub fn mesh() -> Result<Mesh, MeshMergeError> {
		let mut mesh = Mesh::from(Cuboid::default());
		let cube = mesh.clone();
		for _ in 1..Self::SIDE.pow(2) {
			mesh.merge(&cube)?;
		}
		let slots = (0..Self::SIDE.pow(2)).flat_map(|i| {
			let address = [(i / Self::SIDE) as f32, (i % Self::SIDE) as f32];
			std::iter::repeat_n(address, cube.count_vertices())
		});
		mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, slots.collect::<Vec<_>>());
		Ok(mesh)
	}

	pub fn stone(self, row: u32, col: u32) -> Option<Transform> {
		if row >= Self::SIDE || col >= Self::SIDE {
			return None;
		}
		let pitch = 1. / Self::SIDE as f32;
		let center = |i: u32| (i as f32 + 0.5) * pitch - 0.5;
		let t = Transform::from_xyz(center(row), 0., center(col)).with_scale(Vec3::new(
			0.97 * pitch,
			1.,
			0.97 * pitch,
		));
		Some(self.0 * t)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn template_and_cpu_handles_span_the_same_lattice() -> anyhow::Result<()> {
		let cube = Mesh::from(Cuboid::default());
		let mesh = PavingPatch::mesh()?;
		let patch = PavingPatch(Transform::IDENTITY);
		let Some(bevy::mesh::VertexAttributeValues::Float32x2(uv)) =
			mesh.attribute(Mesh::ATTRIBUTE_UV_0)
		else {
			anyhow::bail!("missing paving addresses");
		};
		assert_eq!(uv.len(), 100 * cube.count_vertices());
		for (i, group) in uv.chunks_exact(cube.count_vertices()).enumerate() {
			let (x, z) = (i as u32 / 10, i as u32 % 10);
			assert!(group.iter().all(|slot| *slot == [x as f32, z as f32]));
			let pose = patch.stone(x, z).ok_or_else(|| anyhow::anyhow!("missing stone"))?;
			assert!((pose.translation.abs() + pose.scale * 0.5).cmple(Vec3::splat(0.5)).all());
		}
		assert!(patch.stone(0, 10).is_none());
		Ok(())
	}
}
