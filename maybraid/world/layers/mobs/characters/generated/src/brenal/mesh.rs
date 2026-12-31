//! The same bind vertices, weights and indices feed both draw paths.
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, MeshVertexAttribute, MeshVertexBufferLayoutRef, PrimitiveTopology},
	pbr::{MaterialPipeline, MaterialPipelineKey},
	prelude::*,
	render::{
		render_resource::{
			AsBindGroup, RenderPipelineDescriptor, SpecializedMeshPipelineError, VertexFormat,
		},
		storage::ShaderBuffer,
	},
	shader::ShaderRef,
};

const WEIGHTS: MeshVertexAttribute =
	MeshVertexAttribute::new("BrenalWeights", 0x4252454e, VertexFormat::Float32x4);

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(super) struct Coat {
	#[storage(0, read_only)]
	pub slots: Handle<ShaderBuffer>,
}

impl Material for Coat {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/brenal/coat.wesl").into()
	}
	fn fragment_shader() -> ShaderRef {
		Self::vertex_shader()
	}
	fn enable_prepass() -> bool {
		false
	}
	fn enable_shadows() -> bool {
		false
	}
	fn specialize(
		_: &MaterialPipeline,
		d: &mut RenderPipelineDescriptor,
		layout: &MeshVertexBufferLayoutRef,
		_: MaterialPipelineKey<Self>,
	) -> Result<(), SpecializedMeshPipelineError> {
		d.primitive.cull_mode = None;
		d.vertex.buffers = vec![layout.0.get_layout(&[
			Mesh::ATTRIBUTE_POSITION.at_shader_location(0),
			Mesh::ATTRIBUTE_COLOR.at_shader_location(1),
			WEIGHTS.at_shader_location(2),
		])?];
		Ok(())
	}
}

#[derive(Default)]
struct Hide {
	points: Vec<[f32; 3]>,
	colors: Vec<[f32; 4]>,
	weights: Vec<[f32; 4]>,
	indices: Vec<u32>,
}
impl Hide {
	fn read(bytes: &mut &[u8]) -> Self {
		fn take<const N: usize>(bytes: &mut &[u8]) -> [u8; N] {
			let (part, rest) = bytes.split_first_chunk().expect("truncated Brenal bake");
			*bytes = rest;
			*part
		}
		let count = u32::from_le_bytes(take(bytes));
		let triangles = u32::from_le_bytes(take(bytes));
		let mut h = Self::default();
		for _ in 0..count {
			h.points.push(std::array::from_fn(|_| f32::from_le_bytes(take(bytes))));
			let [r, g, b]: [f32; 3] =
				std::array::from_fn(|_| f32::from(u16::from_le_bytes(take(bytes))) / 65535.);
			h.colors.push([r, g, b, 0.]);
			h.weights.push(take::<4>(bytes).map(|x| f32::from(x) / 255.));
		}
		for _ in 0..triangles * 3 {
			h.indices.push(u32::from(u16::from_le_bytes(take(bytes))));
		}
		h
	}
	fn join(hides: &[Self], start: usize, count: usize) -> Mesh {
		let mut out = Self::default();
		for lane in 0..count {
			let h = &hides[(start + lane) % 3];
			let base = out.points.len() as u32;
			out.points.extend_from_slice(&h.points);
			out.weights.extend_from_slice(&h.weights);
			// The remaining colour component addresses the lane within this draw.
			out.colors.extend(h.colors.iter().map(|&[r, g, b, _]| [r, g, b, lane as f32]));
			out.indices.extend(h.indices.iter().map(|i| base + i));
		}
		Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, out.points)
			.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, out.colors)
			.with_inserted_attribute(WEIGHTS, out.weights)
			.with_inserted_indices(Indices::U32(out.indices))
	}
}

pub(super) struct Templates {
	pub single: [Handle<Mesh>; 3],
	pub pages: [[Handle<Mesh>; 4]; 2],
}

impl Templates {
	pub fn bake(meshes: &mut Assets<Mesh>) -> Self {
		let mut bytes = include_bytes!("kin.bin").as_slice();
		let mut lods = [Vec::new(), Vec::new()];
		for _ in 0..3 {
			for level in &mut lods {
				level.push(Hide::read(&mut bytes));
			}
		}
		assert!(bytes.is_empty());
		Self {
			single: std::array::from_fn(|i| meshes.add(Hide::join(&lods[0], i, 1))),
			pages: lods
				.map(|h| std::array::from_fn(|i| meshes.add(Hide::join(&h, 0, 3 * (i + 1))))),
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn bind_data_has_two_complete_tiers_for_each_look() {
		let mut bytes = include_bytes!("kin.bin").as_slice();
		for _ in 0..3 {
			let near = Hide::read(&mut bytes);
			let far = Hide::read(&mut bytes);
			assert!(far.indices.len() * 4 < near.indices.len());
			for h in [near, far] {
				assert!(h.points.len() > 500);
				assert!(h.indices.iter().all(|&i| (i as usize) < h.points.len()));
				assert!(h.points.iter().flatten().all(|x| x.is_finite()));
				assert!(h.colors.iter().any(|c| c[0] > 0.2));
				for i in 0..4 {
					assert!(h.weights.iter().any(|w| w[i] > 0.95));
				}
			}
		}
		assert!(bytes.is_empty());
	}
}
