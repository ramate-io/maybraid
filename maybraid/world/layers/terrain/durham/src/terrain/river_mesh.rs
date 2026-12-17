//! Locally bisect heightfield triangles around river margins. Both presenters
//! derive the same lattice from the authored capsules, before sampling heights.
//! Tubes and ordinary tiles continue through the volumetric CpuShot path.

use super::{ComposedTerrain, TerrainSdf};
use crate::water::ComposedWater;
use bevy::{
	asset::RenderAssetUsages,
	mesh::{Indices, PrimitiveTopology, VertexAttributeValues},
	prelude::*,
};
use chunk::cascade::CascadeChunk;
use render_item::{
	mesh::{IdentifiedMesh, MeshBuilder, MeshId},
	sdf::cpu_shot::{CpuShotBuilder, WallFaces},
	NormalizeChunk,
};
use std::{collections::HashMap, sync::Arc};
use terrain_watersheds::{HydroFootprint, ReachSegment};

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
		self.0.id().with_suffix(":river-grid-v1")
	}
}

impl MeshBuilder for TerrainMeshBuilder {
	fn build_mesh_impl(&self, chunk: &CascadeChunk) -> Option<Mesh> {
		let terrain = self.0.sdf.terrain();
		if self.0.sdf.is_heightfield() {
			if let Some(grid) = Grid::new(terrain, chunk) {
				return Some(grid.ground(terrain, chunk, self.0.options.wall_faces));
			}
		}
		self.0.build_mesh_impl(chunk)
	}
}

// Five halvings per axis bound refinement even on very coarse overview tiles.
// A distant river needs enough samples to remain connected, without paying
// for the detailed near-field bank or sampling a vertical volume.
const DIVISIONS: u32 = 32;
const FAR_PITCH_M: f32 = 20.0;
const BANK_BAND: f32 = 0.35;
const HALO: f32 = 1.25;

struct Bank<'a> {
	reach: &'a ReachSegment,
	target: f32,
}

impl<'a> Bank<'a> {
	fn new(reach: &'a ReachSegment, pitch: f32) -> Self {
		let target = if pitch >= FAR_PITCH_M {
			(reach.half_width * 0.5).clamp(2.5, 12.0)
		} else {
			(reach.half_width * 0.25).clamp(1.25, 4.0)
		};
		Self { reach, target }
	}

	fn near(&self, point: Vec2, length: f32) -> bool {
		length > self.target * std::f32::consts::SQRT_2
			&& self.reach.sdf(point).abs() <= self.reach.half_width * BANK_BAND + HALO * length
	}
}

#[derive(Default)]
pub(crate) struct Grid {
	points: Vec<Vec2>,
	triangles: Vec<[u32; 3]>,
}

struct Builder<'a> {
	origin: Vec2,
	step: f32,
	banks: Vec<Bank<'a>>,
	indices: HashMap<UVec2, u32>,
	grid: Grid,
}

impl Builder<'_> {
	fn vertex(&mut self, key: UVec2) -> u32 {
		*self.indices.entry(key).or_insert_with(|| {
			let index = self.grid.points.len() as u32;
			self.grid.points.push(key.as_vec2() * self.step);
			index
		})
	}

	// The hypotenuse AC has the same midpoint and split decision from
	// either side. A child midpoint moves by half its edge length L.
	// HALO * (sqrt(2)-1) >= 1/2 ensures a split child always has a
	// split parent, so independent recursion cannot leave a T-junction.
	fn triangle(&mut self, a: UVec2, b: UVec2, c: UVec2) {
		let delta = a.as_vec2() - c.as_vec2();
		if delta.length_squared() > 2.0 {
			let mid = (a + c) / 2;
			let p = self.origin + mid.as_vec2() * self.step;
			let length = delta.length() * self.step;
			if self.banks.iter().any(|bank| bank.near(p, length)) {
				self.triangle(b, mid, a);
				self.triangle(c, mid, b);
				return;
			}
		}
		let tri = [a, b, c].map(|v| self.vertex(v));
		self.grid.triangles.push(tri);
	}

	fn build(mut self, n: u32) -> Grid {
		for j in 0..n {
			for i in 0..n {
				let a = UVec2::new(i, j) * DIVISIONS;
				let c = a + UVec2::splat(DIVISIONS);
				self.triangle(a, UVec2::new(a.x, c.y), c);
				self.triangle(c, UVec2::new(c.x, a.y), a);
			}
		}
		self.grid
	}
}

impl Grid {
	pub(crate) fn new(terrain: &TerrainSdf, chunk: &CascadeChunk) -> Option<Self> {
		let reaches = terrain.hydrology().filter_map(|node| {
			node.river_section.as_ref()?;
			match &node.primitive.footprint {
				HydroFootprint::Reach(reach) => Some(reach),
				_ => None,
			}
		});
		Self::for_reaches(chunk, reaches)
	}

	fn for_reaches<'a>(
		chunk: &CascadeChunk,
		reaches: impl Iterator<Item = &'a ReachSegment>,
	) -> Option<Self> {
		let origin = chunk.origin.xz();
		let extent = chunk.extent_vec().xz();
		if extent.x != extent.y || chunk.omit.is_some() {
			return None;
		}
		let n = chunk.resolution() as u32;
		let pitch = extent.x / n as f32;
		let mut banks = Vec::new();
		for reach in reaches {
			let bank = Bank::new(reach, pitch);
			let pad =
				Vec2::splat(reach.half_width * BANK_BAND + pitch * std::f32::consts::SQRT_2 * HALO);
			let (lo, hi) = reach.aabb();
			if pitch > bank.target
				&& (lo - pad).cmple(origin + extent).all()
				&& (hi + pad).cmpge(origin).all()
			{
				banks.push(bank);
			}
		}
		if banks.is_empty() {
			return None;
		}
		Some(
			Builder {
				origin,
				step: pitch / DIVISIONS as f32,
				banks,
				indices: HashMap::new(),
				grid: Grid::default(),
			}
			.build(n),
		)
	}

	fn ground(self, terrain: &TerrainSdf, chunk: &CascadeChunk, walls: WallFaces) -> Mesh {
		let mut vertices: Vec<_> = self
			.points
			.iter()
			.map(|p| {
				let w = chunk.origin.xz() + *p;
				Vec3::new(
					p.x,
					terrain.height_at_with_all_modulations(w.x, w.y) - chunk.origin.y,
					p.y,
				)
			})
			.collect();
		let extent = chunk.extent_vec().xz();
		let mut indices = Vec::with_capacity(self.triangles.len() * 3);
		let mut skirt_normals = Vec::new();
		for [a, b, c] in self.triangles {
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

	pub(crate) fn water(self, water: &ComposedWater, chunk: &CascadeChunk) -> Option<Mesh> {
		let world = |i: usize| chunk.origin.xz() + self.points[i];
		let levels: Vec<_> = (0..self.points.len())
			.map(|i| {
				let p = world(i);
				let surface = water
					.fills
					.iter()
					.filter_map(|f| f.wet_y_span_at(p.x, p.y, 0.).map(|(_, w)| w))
					.reduce(f32::max)?;
				(surface > water.terrain.height_at_with_all_modulations(p.x, p.y))
					.then_some(surface)
			})
			.collect();
		// Keep only the free surface and one ring of submerged edge vertices.
		// Cap that ring below the bank and never project water uphill.
		let mut heights = vec![f32::INFINITY; levels.len()];
		let mut indices = Vec::new();
		for tri in self.triangles {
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
		for (i, mut h) in heights.into_iter().enumerate() {
			if !h.is_finite() {
				continue;
			}
			if levels[i].is_none() {
				const BURIAL_M: f32 = 0.15;
				let p = world(i);
				h = h.min(water.terrain.height_at_with_all_modulations(p.x, p.y) - BURIAL_M);
			}
			remap[i] = vertices.len() as u32;
			let local = self.points[i];
			vertices.push(Vec3::new(local.x, h - chunk.origin.y, local.y));
		}
		for i in &mut indices {
			*i = remap[*i as usize];
		}
		Some(mesh(vertices, indices, chunk.extent_vec().xz()))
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
