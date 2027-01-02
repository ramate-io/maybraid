//! The same bind vertices, weights and indices feed both draw paths.
#[path = "jaw.rs"]
mod jaw;
use super::{CharacterSpecies, CAP};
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
use std::{
	collections::HashMap,
	sync::{Arc, Weak},
};

const WEIGHTS: MeshVertexAttribute =
	MeshVertexAttribute::new("KinCrowdWeights", 0x4252454e, VertexFormat::Float32x4);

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
			let (part, rest) = bytes.split_first_chunk().expect("truncated crowd bake");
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
	fn append(&mut self, h: &Self, lane: usize, species: CharacterSpecies) {
		let base = self.points.len() as u32;
		self.points.extend_from_slice(&h.points);
		self.weights.extend_from_slice(&h.weights);
		// Reserve four low bits for the lane. The shader dispatches gait
		// from the species index even for a page of mixed body plans.
		let key = lane + 16 * species as usize;
		self.colors.extend(h.colors.iter().map(|&[r, g, b, _]| [r, g, b, key as f32]));
		self.indices.extend(h.indices.iter().map(|i| base + i));
	}

	fn mesh(self) -> Mesh {
		let out = self;
		Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::RENDER_WORLD)
			.with_inserted_attribute(Mesh::ATTRIBUTE_POSITION, out.points)
			.with_inserted_attribute(Mesh::ATTRIBUTE_COLOR, out.colors)
			.with_inserted_attribute(WEIGHTS, out.weights)
			.with_inserted_indices(Indices::U32(out.indices))
	}
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub(super) struct Look(pub CharacterSpecies, pub usize);
pub(super) type Layout = [Option<Look>; CAP];

/// Index the baked slices once. Decode only the looks encountered in this
/// world. Weak references share packed draws without retaining old rosters.
pub(super) struct Templates {
	source: Vec<&'static [u8]>,
	decoded: HashMap<(Look, bool), Hide>,
	singles: HashMap<Look, Handle<Mesh>>,
	packed: HashMap<(Layout, bool), Weak<Handle<Mesh>>>,
}

impl Default for Templates {
	fn default() -> Self {
		let mut pack = include_bytes!("kin.bin").as_slice();
		let mut crowd = include_bytes!("crowd.bin").as_slice();
		let mut source = Vec::new();
		for species in CharacterSpecies::VALUES {
			let bytes = if species == CharacterSpecies::Brenal { &mut pack } else { &mut crowd };
			for _ in 0..6 {
				let vertices = u32::from_le_bytes(bytes[..4].try_into().unwrap()) as usize;
				let triangles = u32::from_le_bytes(bytes[4..8].try_into().unwrap()) as usize;
				let (slice, rest) = bytes.split_at(8 + 22 * vertices + 6 * triangles);
				source.push(slice);
				*bytes = rest;
			}
		}
		assert!(pack.is_empty() && crowd.is_empty());
		Self { source, decoded: default(), singles: default(), packed: default() }
	}
}

impl Templates {
	fn build(&mut self, layout: &[Option<Look>], far: bool) -> Mesh {
		let mut out = Hide::default();
		for (lane, slot) in layout.iter().enumerate() {
			let Some(look) = *slot else { continue };
			let h = self.decoded.entry((look, far)).or_insert_with(|| {
				let index = (look.0 as usize * 3 + look.1) * 2 + usize::from(far);
				let mut bytes = self.source[index];
				let mut hide = Hide::read(&mut bytes);
				hide.add_jaw(look.0, far);
				hide
			});
			out.append(h, lane, look.0);
		}
		out.mesh()
	}

	pub fn single(&mut self, meshes: &mut Assets<Mesh>, look: Look) -> Handle<Mesh> {
		if let Some(mesh) = self.singles.get(&look) {
			return mesh.clone();
		}
		let mesh = meshes.add(self.build(&[Some(look)], false));
		self.singles.insert(look, mesh.clone());
		mesh
	}

	pub fn packed(
		&mut self,
		meshes: &mut Assets<Mesh>,
		layout: Layout,
		far: bool,
	) -> Arc<Handle<Mesh>> {
		let key = (layout, far);
		if let Some(mesh) = self.packed.get(&key).and_then(Weak::upgrade) {
			return mesh;
		}
		let mesh = Arc::new(meshes.add(self.build(&layout, far)));
		self.packed.insert(key, Arc::downgrade(&mesh));
		mesh
	}

	pub fn prune(&mut self) {
		self.packed.retain(|_, mesh| mesh.strong_count() != 0);
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn every_species_has_three_indexed_pairs_in_shader_order() {
		let library = Templates::default();
		for (i, species) in CharacterSpecies::VALUES.into_iter().enumerate() {
			assert_eq!(species as usize, i);
			for look in 0..3 {
				let index = (i * 3 + look) * 2;
				let [near, far] = [index, index + 1].map(|id| {
					let mut bytes = library.source[id];
					let mut h = Hide::read(&mut bytes);
					h.add_jaw(species, id != index);
					let bites =
						matches!(species, CharacterSpecies::Brenal | CharacterSpecies::Croconot);
					assert_eq!(h.weights.iter().any(|w| w[0] < 0.), bites);
					assert_eq!(h.weights.len(), h.points.len());
					assert_eq!(h.colors.len(), h.points.len());
					assert!(bytes.is_empty() && !h.points.is_empty());
					assert!(h.points.iter().flatten().all(|x| x.is_finite()));
					assert!(h.indices.iter().all(|&i| (i as usize) < h.points.len()));
					h.indices.len()
				});
				assert!(near > far && far > 0, "{species:?} look {look}");
			}
		}
	}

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

/// Compact rest-pose hulls from the same near mesh the crowd shader animates.
/// Keep the feet separate so a shot under the belly can still pass through.
/// One shared set per variant, regardless of actor size or current render LOD.
fn hit_parts(look: Look) -> &'static [avian3d::prelude::Collider] {
	use avian3d::prelude::Collider;
	use std::sync::OnceLock;
	static CACHE: [OnceLock<Vec<Collider>>; CharacterSpecies::VALUES.len() * 3] =
		[const { OnceLock::new() }; CharacterSpecies::VALUES.len() * 3];
	let index = look.0 as usize * 3 + look.1;
	CACHE[index].get_or_init(|| {
		let mut data = Templates::default().source[index * 2];
		let hide = Hide::read(&mut data);
		let mut parts: [Vec<Vec3>; 8] = default();
		for (p, w) in hide.points.iter().zip(&hide.weights) {
			let p = Vec3::from_array(*p);
			if w[2] > 0.2 {
				parts[0].push(p);
			}
			if w[3] > 0.3 {
				parts[1].push(p);
			}
			if w[0] > 0.28 {
				parts[4 + usize::from(p.x > 0.) + 2 * usize::from(p.z > 0.)].push(p);
			}
			// Overlap at the neck, shoulder, hip and tail joints.
			if w[0] < 0.8 && w[2] < 0.8 && w[3] < 0.75 {
				if p.z < 0.08 {
					parts[2].push(p);
				}
				if p.z > -0.08 {
					parts[3].push(p);
				}
			}
		}
		parts
			.iter()
			.filter(|pts| pts.len() >= 4)
			.filter_map(|pts| {
				// Sample extrema in the face, edge and corner directions. Bounded
				// complexity even for the detailed jaws and ornamental crests.
				let mut shell = Vec::new();
				for i in 0..27 {
					let d = Vec3::new(
						(i % 3) as f32 - 1.,
						(i / 3 % 3) as f32 - 1.,
						(i / 9) as f32 - 1.,
					);
					if d == Vec3::ZERO {
						continue;
					}
					let p =
						pts.iter().copied().max_by(|a, b| a.dot(d).total_cmp(&b.dot(d))).unwrap();
					shell.push(p + d.normalize() * 0.012);
				}
				Collider::convex_hull(shell.as_slice())
			})
			.collect()
	})
}

pub(super) fn hit_shape(look: Look, height: f32, half: f32) -> player::HitVolumeCollider {
	let shapes = hit_parts(look)
		.iter()
		.cloned()
		.map(|mut part| {
			part.set_scale(Vec3::splat(height), 6);
			(-Vec3::Y * half, Quat::IDENTITY, part)
		})
		.collect();
	player::HitVolumeCollider(avian3d::prelude::Collider::compound(shapes))
}

#[cfg(test)]
#[test]
fn every_quadruped_has_a_separate_head_reaching_the_baked_muzzle() {
	for species in CharacterSpecies::QUADRUPEDS {
		for i in 0..3 {
			let look = Look(species, i);
			let parts = hit_parts(look);
			assert!(parts.len() >= 7, "{species:?} {i}");
			let mut data = Templates::default().source[(species as usize * 3 + i) * 2];
			let hide = Hide::read(&mut data);
			let tip = hide
				.points
				.iter()
				.zip(&hide.weights)
				.filter(|(_, w)| w[2] > 0.3)
				.map(|(p, _)| p[2])
				.fold(0_f32, f32::max);
			let head = parts[0].shape().compute_local_aabb();
			assert!(tip > 0. && head.maxs.z >= tip && head.mins.z > 0., "{species:?} {i}");
			let world = hit_shape(look, 2., 0.8).0.shape().compute_local_aabb();
			assert!(
				world.maxs.z >= tip * 2. && (world.mins.y + 0.8).abs() < 0.04,
				"{species:?} {i}"
			);
		}
	}
}
