//! Shared heightfield extraction for terrain and resting water.
//! A volume carve, clipped height range or unsupported layout uses CpuShot.

mod grid;
use super::{ComposedTerrain, TerrainSdf};
use crate::terrain::sampling::{SamplingDomain, SurfaceModel, SurfaceTopology};
use crate::water::ComposedWater;
use crate::water::WaterColumn;
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
	prelude::*,
};
use chunk::cascade::CascadeChunk;
use grid::Grid;
use render_item::{
	mesh::{IdentifiedMesh, MeshBuilder, MeshId},
	sdf::cpu_shot::{CpuShotBuilder, WallFaces},
	NormalizeChunk,
};
use std::sync::{Arc, Mutex};

#[derive(Clone, Debug)]
pub struct TerrainMeshBuilder(CpuShotBuilder<Arc<ComposedTerrain>>);

impl TerrainMeshBuilder {
	pub fn new(sdf: Arc<ComposedTerrain>) -> Self {
		Self(CpuShotBuilder::new(sdf))
	}

	pub fn with_wall_faces(self, faces: WallFaces) -> Self {
		Self(self.0.with_wall_faces(faces))
	}
}

impl NormalizeChunk for TerrainMeshBuilder {
	fn normalize_chunk(&self, chunk: &CascadeChunk) -> CascadeChunk {
		self.0.normalize_chunk(chunk)
	}
}

impl IdentifiedMesh for TerrainMeshBuilder {
	fn id(&self) -> MeshId {
		self.0.id().with_suffix(":adaptive-surface-v1")
	}
}

impl MeshBuilder for TerrainMeshBuilder {
	fn build_mesh_impl(&self, chunk: &CascadeChunk) -> Option<Mesh> {
		let terrain = self.0.sdf.terrain();
		let domain = SamplingDomain::for_chunk(chunk);
		if self.0.sdf.topology(domain.bounds) == SurfaceTopology::Heightfield {
			if let Some(grid) = terrain.grid(chunk) {
				return Some(grid.ground(chunk, self.0.options.wall_faces));
			}
		}
		self.0.build_mesh_impl(chunk)
	}
}

// Cloned, immutable terrain and its water collector exchange one lattice.
// Keep only the latest tile and never hold the lock during mesh emission.
// TerrainSdf detaches this cache before changing any height inputs.
#[derive(Clone, Default)]
pub(super) struct GridCache(Arc<Mutex<Option<Cached>>>);
struct Cached {
	chunk: CascadeChunk,
	grid: Arc<Grid>,
}

impl TerrainSdf {
	pub(crate) fn grid(&self, chunk: &CascadeChunk) -> Option<Arc<Grid>> {
		let domain = SamplingDomain::for_chunk(chunk);
		if self.topology(domain.bounds) != SurfaceTopology::Heightfield {
			return None;
		}
		let mut cached = self.grid_cache.0.lock().unwrap_or_else(|e| e.into_inner());
		if let Some(entry) = cached.as_ref().filter(|c| c.chunk == *chunk) {
			return Some(entry.grid.clone());
		}
		let hints = self.refinement_hints(domain);
		let start = std::time::Instant::now();
		let grid = Grid::build(chunk, &hints, |p| self.height_at_with_all_modulations(p.x, p.y))?;
		if grid
			.heights
			.iter()
			.any(|y| !(domain.bounds.min.y..=domain.bounds.max.y).contains(y))
		{
			return None;
		}
		debug!("adaptive sampling at {:?} took {:?}", chunk.origin, start.elapsed());
		let grid = Arc::new(grid);
		// Plain terrain has no second consumer. Avoid keeping the CPU
		// lattice resident when no producer requested refinement.
		if !hints.is_empty() {
			*cached = Some(Cached { chunk: *chunk, grid: grid.clone() });
		}
		Some(grid)
	}
}

impl Grid {
	fn ground(&self, chunk: &CascadeChunk, walls: WallFaces) -> Mesh {
		let mut vertices: Vec<_> = self
			.points
			.iter()
			.zip(&self.heights)
			.map(|(p, y)| Vec3::new(p.x, y - chunk.origin.y, p.y))
			.collect();
		let extent = chunk.extent_vec().xz();
		let mut indices = Vec::with_capacity(self.triangles.len() * 3);
		let mut skirt_normals = Vec::new();
		for &[a, b, c] in &self.triangles {
			indices.extend([a, b, c]);
			if !walls.any() {
				continue;
			}
			for (i, j) in [(a, b), (b, c), (c, a)] {
				let (u, v) = (vertices[i as usize], vertices[j as usize]);
				if (u.x == v.x && ((walls.neg_x && u.x == 0.) || (walls.pos_x && u.x == extent.x)))
					|| (u.z == v.z
						&& ((walls.neg_z && u.z == 0.) || (walls.pos_z && u.z == extent.y)))
				{
					// A wall ending at the floor has only one triangle.
					// Keep the skirt normals separate from the top surface.
					let k = vertices.len() as u32;
					match (u.y > 0., v.y > 0.) {
						(true, true) => {
							vertices.extend([u, v, v.with_y(0.), u.with_y(0.)]);
							indices.extend([k, k + 3, k + 2, k, k + 2, k + 1]);
						}
						(true, false) => {
							vertices.extend([u, u.with_y(0.), v.with_y(0.)]);
							indices.extend([k, k + 1, k + 2]);
						}
						(false, true) => {
							vertices.extend([u.with_y(0.), v.with_y(0.), v]);
							indices.extend([k, k + 1, k + 2]);
						}
						(false, false) => continue,
					}
					// Angle weighting can round to zero for long, thin walls.
					// The edge direction gives the exact horizontal normal.
					let outward = (v - u).cross(Vec3::Y).normalize().to_array();
					skirt_normals.resize(vertices.len() - self.points.len(), outward);
				}
			}
		}
		let mut surface = mesh(vertices, indices, extent);
		if let Some(VertexAttributeValues::Float32x3(normals)) =
			surface.attribute_mut(Mesh::ATTRIBUTE_NORMAL)
		{
			normals[self.points.len()..].copy_from_slice(&skirt_normals);
		}
		surface
	}

	pub(crate) fn water(
		&self,
		water: &ComposedWater,
		chunk: &CascadeChunk,
	) -> Option<(Mesh, Vec<Option<WaterColumn>>)> {
		let world = |i: usize| chunk.origin.xz() + self.points[i];
		let levels: Vec<_> = (0..self.points.len())
			.map(|i| {
				let p = world(i);
				water.column_above(p.x, p.y, self.heights[i]).map(|column| column.surface)
			})
			.collect();
		// Keep only the free surface and one ring of submerged edge vertices.
		// Cap that ring below the bank and never project water uphill.
		let mut heights = vec![f32::INFINITY; levels.len()];
		let mut indices = Vec::new();
		for &tri in &self.triangles {
			let Some(top) = tri.iter().filter_map(|&i| levels[i as usize]).reduce(f32::min) else {
				continue;
			};
			for i in tri {
				let h = &mut heights[i as usize];
				*h = h.min(levels[i as usize].unwrap_or(top));
				indices.push(i);
			}
		}
		if indices.is_empty() {
			return None;
		}
		let mut vertices = Vec::new();
		let mut remap = vec![0; heights.len()];
		let mut columns = Vec::new();
		for (i, mut h) in heights.into_iter().enumerate() {
			if !h.is_finite() {
				continue;
			}
			if levels[i].is_none() {
				const BURIAL_M: f32 = 0.15;
				h = h.min(self.heights[i] - BURIAL_M);
			}
			columns.push(levels[i].map(|surface| WaterColumn { surface, bed: self.heights[i] }));
			remap[i] = vertices.len() as u32;
			let local = self.points[i];
			vertices.push(Vec3::new(local.x, h - chunk.origin.y, local.y));
		}
		for i in &mut indices {
			*i = remap[*i as usize];
		}
		Some((mesh(vertices, indices, chunk.extent_vec().xz()), columns))
	}
}

fn mesh(vertices: Vec<Vec3>, indices: Vec<u32>, extent: Vec2) -> Mesh {
	let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
	let uv: Vec<_> = vertices.iter().map(|v| (v.xz() / extent).to_array()).collect();
	mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vertices);
	mesh.insert_attribute(Mesh::ATTRIBUTE_UV_0, uv);
	mesh.insert_indices(Indices::U32(indices));
	mesh.compute_smooth_normals();
	mesh
}

#[cfg(test)]
mod tests;
