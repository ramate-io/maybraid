//! One immutable weight stream per look, one shared material and pose buffer.
//! A palette contains bind-relative matrices. No auxiliary joint entities.
use bevy::{
	asset::{io::Reader, AssetLoader, LoadContext},
	mesh::{MeshVertexAttribute, MeshVertexBufferLayoutRef, VertexAttributeValues},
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
use std::io::{Error, ErrorKind};
pub(super) const JOINTS: usize = 20;
pub(super) const IDS: MeshVertexAttribute =
	MeshVertexAttribute::new("KinJoints", 0x4b494e01, VertexFormat::Uint8x4);
const WEIGHTS: MeshVertexAttribute =
	MeshVertexAttribute::new("KinWeights", 0x4b494e02, VertexFormat::Unorm8x4);

#[derive(Asset, TypePath)]
pub(super) struct Binding {
	pub pivots: [Vec3; JOINTS],
	pub(super) records: Vec<u8>,
}

impl Binding {
	pub(super) fn valid_records(bytes: &[u8]) -> bool {
		bytes.chunks_exact(8).all(|b| {
			b[..4].iter().all(|&i| (i as usize) < JOINTS)
				&& b[4..].iter().map(|&x| x as u16).sum::<u16>() == 255
		})
	}
	pub(super) fn decode(data: Vec<u8>) -> Result<Self, Error> {
		const HEADER: usize = JOINTS * 12;
		let invalid = || Error::new(ErrorKind::InvalidData, "invalid Kin binding");
		if data.len() <= HEADER || !(data.len() - HEADER).is_multiple_of(8) {
			return Err(invalid());
		}
		let mut pivots = [Vec3::ZERO; JOINTS];
		for (p, b) in pivots.iter_mut().zip(data.chunks_exact(12)) {
			*p = Vec3::from_array(std::array::from_fn(|i| {
				f32::from_le_bytes(b[i * 4..i * 4 + 4].try_into().unwrap())
			}));
			if !p.is_finite() {
				return Err(invalid());
			}
		}
		if !Self::valid_records(&data[HEADER..]) {
			return Err(invalid());
		}
		Ok(Self { pivots, records: data[HEADER..].to_vec() })
	}
	// Mesh assets are shared across all actors wearing this exact look.
	pub fn attach(&self, mesh: &mut Mesh) -> bool {
		if mesh.count_vertices() != self.records.len() / 8
			|| !mesh.contains_attribute(Mesh::ATTRIBUTE_COLOR)
		{
			return false;
		}
		let (ids, weights): (Vec<[u8; 4]>, Vec<[u8; 4]>) = self
			.records
			.chunks_exact(8)
			.map(|r| (<[u8; 4]>::try_from(&r[..4]).unwrap(), <[u8; 4]>::try_from(&r[4..]).unwrap()))
			.unzip();
		mesh.insert_attribute(IDS, VertexAttributeValues::Uint8x4(ids));
		mesh.insert_attribute(WEIGHTS, VertexAttributeValues::Unorm8x4(weights));
		true
	}
	pub fn attached(mesh: &Mesh) -> bool {
		mesh.contains_attribute(IDS) && mesh.contains_attribute(WEIGHTS)
	}
}
#[derive(Default, TypePath)]
pub(super) struct Loader;
impl AssetLoader for Loader {
	type Asset = Binding;
	type Settings = ();
	type Error = Error;
	async fn load(
		&self,
		reader: &mut dyn Reader,
		_: &(),
		_: &mut LoadContext<'_>,
	) -> Result<Binding, Error> {
		let mut data = Vec::new();
		reader.read_to_end(&mut data).await?;
		Binding::decode(data)
	}
	fn extensions(&self) -> &[&str] {
		&["weights"]
	}
}

#[derive(Asset, TypePath, AsBindGroup, Clone, Debug)]
pub(super) struct Wash {
	#[storage(0, read_only)]
	pub palette: Handle<ShaderBuffer>,
}
impl Material for Wash {
	fn vertex_shader() -> ShaderRef {
		concat!("embedded://", env!("CARGO_CRATE_NAME"), "/kin/skin.wesl").into()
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
			IDS.at_shader_location(2),
			WEIGHTS.at_shader_location(3),
		])?];
		Ok(())
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn reject_corrupt_weights() {
		let mut data = vec![0; JOINTS * 12 + 8];
		assert!(Binding::decode(data.clone()).is_err());
		data[JOINTS * 12 + 4] = 255;
		assert!(Binding::decode(data.clone()).is_ok());
		data[JOINTS * 12] = JOINTS as u8;
		assert!(Binding::decode(data.clone()).is_err());
		data.pop();
		assert!(Binding::decode(data).is_err());
	}
}
