//! Tiny immutable tube / leaf templates. Final shape is generated in the vertex shader.

use crate::layout::WoodLod;

/// One template vertex: `t` along the primitive, `radial_or_u` around a tube or across a leaf.
#[derive(Clone, Copy, Debug)]
pub struct TemplateVertex {
	pub t: f32,
	pub radial: f32,
}

#[derive(Clone, Debug)]
pub struct WoodTemplate {
	pub lod: WoodLod,
	pub vertices: Vec<TemplateVertex>,
	pub indices: Vec<u32>,
}

impl WoodTemplate {
	pub fn for_lod(lod: WoodLod) -> Self {
		let rings = lod.rings();
		let sides = lod.sides();
		let mut vertices = Vec::with_capacity((rings * sides + 1) as usize);
		for ring in 0..rings {
			let t = ring as f32 / (rings - 1).max(1) as f32;
			for side in 0..sides {
				vertices.push(TemplateVertex { t, radial: side as f32 / sides as f32 });
			}
		}
		// Tip cap centre. `radial < 0` is the sentinel the wood shader uses.
		vertices.push(TemplateVertex { t: 1.0, radial: -1.0 });
		let cap = (rings * sides) as u32;
		let mut indices = Vec::new();
		for ring in 0..rings.saturating_sub(1) {
			for side in 0..sides {
				let a = ring * sides + side;
				let b = ring * sides + (side + 1) % sides;
				let c = (ring + 1) * sides + side;
				let d = (ring + 1) * sides + (side + 1) % sides;
				indices.extend_from_slice(&[a, c, b, b, c, d]);
			}
		}
		// Close the root with existing vertices. Adjacent LODs can have
		// different side counts even with an identical joint plane.
		for side in 1..sides - 1 {
			indices.extend_from_slice(&[0, side, side + 1]);
		}
		let last = (rings - 1) * sides;
		for side in 0..sides {
			let a = last + side;
			let b = last + (side + 1) % sides;
			indices.extend_from_slice(&[a, cap, b]);
		}
		Self { lod, vertices, indices }
	}

	pub fn vertex_bytes(&self) -> Vec<u8> {
		let mut bytes = Vec::with_capacity(self.vertices.len() * Self::VERTEX_STRIDE as usize);
		for vertex in &self.vertices {
			bytes.extend_from_slice(&vertex.t.to_le_bytes());
			bytes.extend_from_slice(&vertex.radial.to_le_bytes());
		}
		bytes
	}

	pub fn index_bytes(&self) -> Vec<u8> {
		self.indices.iter().flat_map(|i| i.to_le_bytes()).collect()
	}

	pub const VERTEX_STRIDE: u64 = 8;
}

#[derive(Clone, Debug)]
pub struct LeafTemplate {
	pub vertices: Vec<TemplateVertex>,
	pub indices: Vec<u32>,
}

impl LeafTemplate {
	// Append 12 frond slots and a second template-sized range for indexed crowns.
	// The indirect base vertex identifies the range in the shared shader.
	// Vertex fetch must be in bounds even though authored kits use the ID only.
	const FROND_VERTICES: usize = 12;

	pub(crate) fn draw_vertices(&self, fronds: bool) -> Vec<u8> {
		let mut bytes = self.vertex_bytes();
		if fronds {
			bytes.resize(
				2 * bytes.len() + Self::FROND_VERTICES * WoodTemplate::VERTEX_STRIDE as usize,
				0,
			);
		}
		bytes
	}

	/// Each vertex is a shared invocation slot. Authored foliage expands the
	/// source kit in WESL; experimental cards retain their original fan UVs.
	pub const TEARDROP_INDEX_COUNT: u32 = 432;

	pub fn teardrop() -> Self {
		Self::for_lod(WoodLod::Near)
	}

	pub fn index_count_for(lod: WoodLod) -> u32 {
		match lod {
			WoodLod::Near => 432,
			WoodLod::Mid => 228,
			WoodLod::Far => 120,
		}
	}

	pub fn vertex_count_for(lod: WoodLod) -> u32 {
		Self::index_count_for(lod)
	}

	pub fn for_lod(lod: WoodLod) -> Self {
		let fan = [
			(0.0, 0.0),
			(0.12, -1.0),
			(0.38, -1.0),
			(0.68, -1.0),
			(0.96, -1.0),
			(0.96, 1.0),
			(0.68, 1.0),
			(0.38, 1.0),
			(0.12, 1.0),
		];
		let fan_indices = [0, 1, 2, 0, 2, 3, 0, 3, 4, 0, 4, 5, 0, 5, 6, 0, 6, 7, 0, 7, 8];
		let count = Self::index_count_for(lod);
		let vertices = (0..count)
			.map(|index| {
				let (t, radial) = fan[fan_indices.get(index as usize).copied().unwrap_or(0)];
				TemplateVertex { t, radial }
			})
			.collect();
		Self { vertices, indices: (0..count).collect() }
	}

	pub fn vertex_bytes(&self) -> Vec<u8> {
		let mut bytes =
			Vec::with_capacity(self.vertices.len() * WoodTemplate::VERTEX_STRIDE as usize);
		for vertex in &self.vertices {
			bytes.extend_from_slice(&vertex.t.to_le_bytes());
			bytes.extend_from_slice(&vertex.radial.to_le_bytes());
		}
		bytes
	}

	pub fn index_bytes(&self) -> Vec<u8> {
		self.indices.iter().flat_map(|i| i.to_le_bytes()).collect()
	}

	pub fn index_count(&self) -> u32 {
		self.indices.len() as u32
	}
}

#[cfg(test)]
mod tests {
	use super::*;

	#[test]
	fn frond_draw_fetches_exactly_the_appended_vertices() {
		for lod in [WoodLod::Near, WoodLod::Mid, WoodLod::Far] {
			let leaf = LeafTemplate::for_lod(lod);
			let base = leaf.index_count() as usize;
			let bytes = leaf.draw_vertices(true);
			assert!(bytes.starts_with(&leaf.draw_vertices(false)));
			let end = bytes.len() / WoodTemplate::VERTEX_STRIDE as usize;
			let fetched =
				leaf.indices[..LeafTemplate::FROND_VERTICES].iter().map(|&i| base + i as usize);
			assert!(fetched.eq(base..base + LeafTemplate::FROND_VERTICES));
			assert_eq!(end, base * 2 + LeafTemplate::FROND_VERTICES);
		}
		assert!(include_str!("shaders/finalize.wesl")
			.contains("DrawIndexedIndirect(12u, count, 0u, i32(foliage.index_count), 0u)"));
	}

	#[test]
	fn foliage_tessellation_counts_match_gpu_indirect_arguments() {
		let expected = [432, 228, 120];
		for (lod, count) in [WoodLod::Near, WoodLod::Mid, WoodLod::Far].into_iter().zip(expected) {
			let template = LeafTemplate::for_lod(lod);
			assert_eq!(template.index_count(), count);
			assert_eq!(template.index_count(), LeafTemplate::index_count_for(lod));
			assert_eq!(template.vertices.len() as u32, LeafTemplate::vertex_count_for(lod));
			assert!(template.indices.iter().all(|&index| index < template.vertices.len() as u32));
		}
		assert!(include_str!("shaders/finalize.wesl").contains("(432u, 228u, 120u)"));
	}

	#[test]
	fn every_tube_edge_has_an_opposite_edge() {
		for lod in [WoodLod::Near, WoodLod::Mid, WoodLod::Far] {
			let template = WoodTemplate::for_lod(lod);
			let mut edges = std::collections::HashSet::new();
			for tri in template.indices.chunks_exact(3) {
				for i in 0..3 {
					let edge = (tri[i], tri[(i + 1) % 3]);
					assert!(edges.insert(edge));
				}
			}
			assert!(edges.iter().all(|&(a, b)| edges.contains(&(b, a))));
		}
	}

	#[test]
	fn wood_templates_match_lod_counts() -> anyhow::Result<()> {
		for lod in [WoodLod::Near, WoodLod::Mid, WoodLod::Far] {
			let template = WoodTemplate::for_lod(lod);
			assert_eq!(template.indices.len() as u32, lod.index_count());
			assert_eq!(template.vertices.len() as u32, lod.vertex_count());
			assert!(template.vertices.iter().any(|v| v.radial < 0.0));
		}
		assert!(include_str!("shaders/finalize.wesl").contains("(282u, 138u, 66u)"));
		Ok(())
	}

	#[test]
	fn foliage_slots_retain_the_legacy_card_fan() -> anyhow::Result<()> {
		let leaf = LeafTemplate::teardrop();
		assert_eq!(leaf.index_count(), LeafTemplate::TEARDROP_INDEX_COUNT);
		assert_eq!(leaf.vertices.len(), 432);
		let tip_u = leaf
			.vertices
			.iter()
			.filter(|vertex| vertex.t > 0.9)
			.map(|vertex| vertex.radial.abs())
			.fold(0.0_f32, f32::max);
		assert!(tip_u > 0.5, "two-sided tip, not a spike");
		Ok(())
	}
}
