//! Water mesh material used when building water instances.

use bevy::prelude::*;
use terrain_shaders::RefractionWater;

/// Material used when building water instances.
///
/// Mesh `res_2` and origin-cell bounds come from the sibling [`crate::terrain::Terrain`]
/// cell / [`crate::terrain::cell::TerrainCellLayout`] — not from this resource — so
/// water and terrain always share one cascade lattice.
#[derive(Resource, Clone)]
pub struct WaterMeshAssets {
	pub material: Handle<RefractionWater>,
}

lod::seeded_root!(WaterMeshAssets);

use crate::water::ComposedWater;
use bevy::mesh::VertexAttributeValues;
use chunk::cascade::CascadeChunk;
use render_item::{
	mesh::{IdentifiedMesh, MeshBuilder, MeshId},
	sdf::cpu_shot::{CpuShotOptions, CpuShotSdf},
	NormalizeChunk,
};
use std::collections::HashMap;
use terrain_shaders::{
	ATTRIBUTE_WATER_BODY, ATTRIBUTE_WATER_FLOW, ATTRIBUTE_WATER_PITCH, ATTRIBUTE_WATER_REST,
};

/// Static mesh recipe. Flow inputs live in the composed SDF identity; the version
/// suffix invalidates older meshes when the visual attribute contract changes.
#[derive(Debug, Clone)]
pub struct WaterMesh {
	pub water: ComposedWater,
}
impl WaterMesh {
	pub fn new(water: ComposedWater) -> Self {
		Self { water }
	}
	/// Both sides of every boundary rest at zero displacement, including coarse
	/// edges interpolated across several fine vertices. No neighboring LOD query.
	pub fn edge_envelope(local: Vec3, extent: Vec3, pitch: f32) -> f32 {
		let distance =
			local.x.min(extent.x - local.x).min(local.z).min(extent.z - local.z).max(0.0);
		// Every programmable swell is pitch-filtered by the shader. The default
		// 64 m band vanishes at >= 16 m pitch; coarser rings retain longer swells.
		// Coarse overview meshes above the playable 80 m pitch shade waves only.
		if pitch > 90.0 {
			return 0.0;
		}
		let t = (distance / (pitch * 2.0).max(1.0)).clamp(0.0, 1.0);
		t * t * (3.0 - 2.0 * t)
	}
}
impl NormalizeChunk for WaterMesh {
	fn normalize_chunk(&self, chunk: &CascadeChunk) -> CascadeChunk {
		*chunk
	}
}
impl IdentifiedMesh for WaterMesh {
	fn id(&self) -> MeshId {
		self.water.id().with_suffix(":water-visual-v3")
	}

	fn custom_vertex_attributes(&self) -> &'static [bevy::mesh::MeshVertexAttribute] {
		&[ATTRIBUTE_WATER_REST, ATTRIBUTE_WATER_FLOW, ATTRIBUTE_WATER_BODY, ATTRIBUTE_WATER_PITCH]
	}
}
impl MeshBuilder for WaterMesh {
	fn build_mesh_impl(&self, chunk: &CascadeChunk) -> Option<Mesh> {
		let mut mesh = self.water.cpu_chunk_mesh(chunk, &CpuShotOptions::default())?;
		let VertexAttributeValues::Float32x3(positions) =
			mesh.attribute(Mesh::ATTRIBUTE_POSITION)?
		else {
			return None;
		};
		let extent = chunk.extent_vec();
		let pitch = extent.x.max(extent.z) / (chunk.resolution() as f32);
		let pitches = vec![pitch; positions.len()];
		let mut rests = Vec::with_capacity(positions.len());
		let mut flows = Vec::with_capacity(positions.len());
		let mut bodies = Vec::with_capacity(positions.len());
		// CpuShot shares vertices within a cube, not across neighboring cubes.
		// A flat 32² patch therefore has 4096 vertices but only 33² XZ samples.
		// Memoize exact query inputs for this build only (including dry results).
		// No quantization, cross-cell state, or iteration-dependent output.
		let mut surface_samples =
			HashMap::with_capacity(positions.len().min((chunk.resolution() + 1).pow(2)));
		for position in positions {
			let local = Vec3::from_array(*position);
			let world = local + chunk.origin;
			let sample = *surface_samples
				.entry((world.x.to_bits(), world.z.to_bits()))
				.or_insert_with(|| self.water.surface_at(world.x, world.z));
			// MC also emits vertical carve walls below W. Never give these a
			// surface normal or displace them as if they were free water.
			if let Some(sample) = sample.filter(|s| (s.surface - world.y).abs() <= 0.1) {
				rests.push([
					sample.rest_normal.x,
					sample.rest_normal.y,
					sample.rest_normal.z,
					sample.clearance,
				]);
				flows.push([
					sample.velocity.x,
					sample.velocity.y,
					sample.turbulence,
					Self::edge_envelope(local, extent, pitch),
				]);
				bodies.push(sample.body_key as f32);
			} else {
				rests.push([0.0, 1.0, 0.0, 0.0]);
				flows.push([0.0; 4]);
				bodies.push(0.0);
			}
		}
		mesh.insert_attribute(ATTRIBUTE_WATER_REST, rests);
		mesh.insert_attribute(ATTRIBUTE_WATER_FLOW, flows);
		mesh.insert_attribute(ATTRIBUTE_WATER_BODY, bodies);
		mesh.insert_attribute(ATTRIBUTE_WATER_PITCH, pitches);
		Some(mesh)
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	#[test]
	fn mixed_resolution_edges_share_rest_displacement() {
		for fine in [160.0, 320.0, 640.0] {
			let extent = Vec3::splat(fine);
			for z in [0.0, fine * 0.25, fine * 0.5, fine] {
				for pitch in [5.0, 8.0, 16.0, 20.0, 80.0] {
					for point in [
						Vec3::new(0.0, 0.0, z),
						Vec3::new(fine, 0.0, z),
						Vec3::new(z, 0.0, 0.0),
						Vec3::new(z, 0.0, fine),
					] {
						assert_eq!(WaterMesh::edge_envelope(point, extent, pitch), 0.0);
					}
				}
			}
			assert!(
				WaterMesh::edge_envelope(Vec3::new(fine * 0.5, 0.0, fine * 0.5), extent, 5.0) > 0.0
			);
		}
	}
	#[test]
	fn cached_mesh_contains_finite_visual_data_and_stable_identity() -> anyhow::Result<()> {
		use crate::terrain::sdf::TerrainSdf;
		use terrain_stamps::{CircleRegion, Region2D};
		use terrain_watersheds::{WaterFill, WaterSurface};
		let water = ComposedWater::compose(
			TerrainSdf::new(1, 20.0),
			vec![WaterFill {
				surface: WaterSurface::Flat {
					level: 40.0,
					region: Region2D::Circle(CircleRegion { center: Vec2::ZERO, radius: 1000.0 }),
				},
			}],
		);
		let builder = WaterMesh::new(water);
		let chunk = CascadeChunk {
			origin: Vec3::new(-32.0, 0.0, -32.0),
			size: 80.0,
			extent: Some(Vec3::new(64.0, 80.0, 64.0)),
			res_2: 3,
			..default()
		};
		let mesh = builder.build_mesh(&chunk).ok_or_else(|| anyhow::anyhow!("water mesh"))?;
		let baseline = builder
			.water
			.cpu_chunk_mesh(&chunk, &CpuShotOptions::default())
			.ok_or_else(|| anyhow::anyhow!("baseline water mesh"))?;
		assert_eq!(
			mesh.attribute(Mesh::ATTRIBUTE_POSITION),
			baseline.attribute(Mesh::ATTRIBUTE_POSITION)
		);
		assert_eq!(mesh.get_index_buffer_bytes(), baseline.get_index_buffer_bytes());
		assert_eq!(mesh.count_vertices(), baseline.count_vertices());
		assert_eq!(mesh.get_vertex_size() - baseline.get_vertex_size(), 40);
		let Some(VertexAttributeValues::Float32(pitches)) = mesh.attribute(ATTRIBUTE_WATER_PITCH)
		else {
			anyhow::bail!("pitch attributes missing")
		};
		// XZ extent / resolution is 8 m, while size/Y would incorrectly give 10 m.
		assert_eq!(pitches.len(), mesh.count_vertices());
		assert!(pitches.iter().all(|&pitch| pitch == 8.0));
		let Some(VertexAttributeValues::Float32x4(rest)) = mesh.attribute(ATTRIBUTE_WATER_REST)
		else {
			anyhow::bail!("rest attributes missing")
		};
		let Some(VertexAttributeValues::Float32x4(flow)) = mesh.attribute(ATTRIBUTE_WATER_FLOW)
		else {
			anyhow::bail!("flow attributes missing")
		};
		assert!(!rest.is_empty());
		assert!(rest.iter().all(|v| v.iter().all(|x| x.is_finite()) && v[3] > 0.0));
		assert!(flow.iter().all(|v| v[0] == 0.0 && v[1] == 0.0 && (0.0..=1.0).contains(&v[3])));
		let Some(VertexAttributeValues::Float32x3(positions)) =
			mesh.attribute(Mesh::ATTRIBUTE_POSITION)
		else {
			anyhow::bail!("positions missing")
		};
		let mut shared = HashMap::new();
		let mut duplicate_count = 0;
		for ((position, rest), flow) in positions.iter().zip(rest).zip(flow) {
			let key = position.map(f32::to_bits);
			if let Some(previous) = shared.insert(key, (*rest, *flow)) {
				assert_eq!(
					previous,
					(*rest, *flow),
					"neighboring cube vertices must retain identical channels"
				);
				duplicate_count += 1;
			}
		}
		assert!(duplicate_count > 0, "fixture must exercise shared cube corners");
		assert_eq!(builder.id(), builder.clone().id());
		assert_ne!(builder.id(), builder.water.id());
		assert_ne!(builder.id(), builder.water.id().with_suffix(":water-visual-v2"));
		// This is the descriptor path used by DiskMeshCache. In particular, the
		// new pitch channel must survive reload rather than only exist in memory.
		let mut deserializer = bevy::mesh::MeshDeserializer::new();
		for attribute in builder.custom_vertex_attributes() {
			deserializer.add_custom_vertex_attribute(attribute.name, *attribute);
		}
		let restored =
			deserializer.deserialize(bevy::mesh::SerializedMesh::from_mesh(mesh.clone()));
		assert_eq!(restored.get_vertex_size(), mesh.get_vertex_size());
		for (attribute, values) in mesh.attributes() {
			assert_eq!(restored.attribute(*attribute), Some(values));
		}
		assert_eq!(WaterMesh::edge_envelope(Vec3::splat(500.0), Vec3::splat(1000.0), 100.0), 0.0);
		Ok(())
	}
	/// Production HCSG + CpuShot cost at the seed-42 regional lake used by the
	/// capture route. Three cells only; no renderer, actor loop or streamed window.
	#[test]
	#[ignore = "manual generated lake mesh CPU/memory diagnostic; --ignored --nocapture"]
	fn generated_lake_mesh_diagnostic() -> anyhow::Result<()> {
		use crate::terrain::{
			cell::cell_bounds, host::mesh_assets, host::playable_world_cell_layout,
			render::cascade_chunk_for_cell, Terrain, TerrainConfig, TerrainCoverage,
			TerrainStampConfigs, WatershedConfigs,
		};
		use crate::water::Water;
		use lod::{
			gen::Id,
			hcsg::{universal_bounds, GenerationContext, HcsgStorage},
		};
		use std::{hint::black_box, time::Instant};

		let seed = 42;
		let center = Vec3::new(14_743.0, -348.0, 25_824.0);
		eprintln!("generated_lake_mesh seed={seed} route_center={center:?} build_profile={} rayon_threads_env={:?} samples_per_variant=2; vertex_bytes=CPU-packed-buffer index_bytes=CPU-packed-buffer; HCSG caches cold for each ring; no GPU timing", if cfg!(debug_assertions) { "debug" } else { "release" }, std::env::var("RAYON_NUM_THREADS").ok());
		for (cell_size, expected_res_2) in [(160.0, 5), (320.0, 4), (640.0, 3)] {
			let storage = HcsgStorage::default();
			let layout = playable_world_cell_layout();
			storage.seed(TerrainStampConfigs::from_world_seed(seed), universal_bounds());
			storage.seed(WatershedConfigs::default().with_seed(seed), universal_bounds());
			storage.seed(
				mesh_assets(
					TerrainConfig::new(seed),
					Handle::default(),
					TerrainCoverage::PlayableWorld,
					8,
				),
				universal_bounds(),
			);
			storage.seed(WaterMeshAssets { material: Handle::default() }, universal_bounds());
			storage.seed(layout.clone(), universal_bounds());
			let cell = cell_bounds(
				(center.x / cell_size).floor() as i32,
				(center.z / cell_size).floor() as i32,
				cell_size,
				layout.vertical_half_extent,
			);
			let id = Id::from_cell(cell);
			let mut cx = GenerationContext::new(&storage);
			let start = Instant::now();
			let terrain = cx
				.get_or_generate::<Terrain>(id)
				.ok_or_else(|| anyhow::anyhow!("generated lake terrain missing at {cell:?}"))?;
			let terrain_generation = start.elapsed();
			let start = Instant::now();
			let water = cx
				.get_or_generate::<Water>(id)
				.ok_or_else(|| anyhow::anyhow!("generated lake water missing at {cell:?}"))?;
			let water_generation = start.elapsed();
			assert_eq!(terrain.res_2, expected_res_2);
			assert_eq!(water.res_2, terrain.res_2);
			let chunk = cascade_chunk_for_cell(cell, terrain.res_2);
			let start = Instant::now();
			for _ in 0..100 {
				black_box(cx.get_or_generate::<Water>(id));
			}
			let warm_lookup_ns = start.elapsed().as_nanos() / 100;
			eprintln!("generated_lake_mesh cell_size={cell_size} res2={} origin={:?} terrain_hcsg_cold_us={} water_hcsg_additional_us={} water_hcsg_warm_lookup_ns={warm_lookup_ns} fills={} stores={:?}", terrain.res_2, chunk.origin, terrain_generation.as_micros(), water_generation.as_micros(), water.fills.len(), storage.store_sizes());

			let start = Instant::now();
			let terrain_mesh = terrain
				.mesh_builder()
				.build_mesh(&chunk)
				.ok_or_else(|| anyhow::anyhow!("generated terrain mesh empty"))?;
			eprintln!("generated_lake_mesh cell_size={cell_size} variant=terrain elapsed_us={} vertices={} vertex_bytes={} index_bytes={} bytes_per_vertex={}", start.elapsed().as_micros(), terrain_mesh.count_vertices(), terrain_mesh.get_vertex_buffer_size(), terrain_mesh.get_index_buffer_bytes().map_or(0,|v|v.len()), terrain_mesh.get_vertex_size());
			drop(terrain_mesh);

			// Alternate order to avoid giving either variant the first allocation /
			// instruction-cache warmup on both samples. Both build actual geometry;
			// baseline is this same generated water without the new visual channels.
			for trial in 0..2 {
				for visual in [trial == 1, trial == 0] {
					let start = Instant::now();
					let mesh = if visual {
						WaterMesh::new(water.sdf.clone()).build_mesh(&chunk)
					} else {
						water.sdf.cpu_chunk_mesh(&chunk, &CpuShotOptions::default())
					}
					.ok_or_else(|| anyhow::anyhow!("generated water mesh empty"))?;
					let elapsed = start.elapsed();
					let unique_xz_samples = match mesh.attribute(Mesh::ATTRIBUTE_POSITION) {
						Some(VertexAttributeValues::Float32x3(positions)) => positions
							.iter()
							.map(|p| {
								(
									(p[0] + chunk.origin.x).to_bits(),
									(p[2] + chunk.origin.z).to_bits(),
								)
							})
							.collect::<std::collections::HashSet<_>>()
							.len(),
						_ => 0,
					};
					let wet_vertices = match mesh.attribute(ATTRIBUTE_WATER_REST) {
						Some(VertexAttributeValues::Float32x4(values)) => {
							values.iter().filter(|v| v[3] > 0.0).count()
						}
						_ => 0,
					};
					if visual {
						let expected_pitch = cell_size / ((1u32 << expected_res_2) as f32);
						let Some(VertexAttributeValues::Float32(pitches)) =
							mesh.attribute(ATTRIBUTE_WATER_PITCH)
						else {
							anyhow::bail!("generated mesh missing shared-lattice pitch");
						};
						anyhow::ensure!(
							pitches.len() == mesh.count_vertices()
								&& pitches.iter().all(|p| *p == expected_pitch),
							"generated water pitch mismatch at {cell:?}"
						);
						anyhow::ensure!(
							wet_vertices > 0,
							"fixture must contain actual exposed water at {cell:?}"
						);
					}
					eprintln!("generated_lake_mesh cell_size={cell_size} variant={} trial={trial} elapsed_us={} vertices={} unique_xz_samples={unique_xz_samples} wet_vertices={wet_vertices} vertex_bytes={} index_bytes={} bytes_per_vertex={}", if visual { "water_visual" } else { "water_geometry_baseline" }, elapsed.as_micros(), mesh.count_vertices(), mesh.get_vertex_buffer_size(), mesh.get_index_buffer_bytes().map_or(0,|v|v.len()), mesh.get_vertex_size());
					black_box(mesh);
				}
			}
		}
		Ok(())
	}
}
