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
use terrain_shaders::{ATTRIBUTE_WATER_BODY, ATTRIBUTE_WATER_FLOW, ATTRIBUTE_WATER_REST};

/// Static mesh recipe. Flow inputs live in the composed SDF identity; the version
/// suffix invalidates older meshes when visual attributes or their sampling change.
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
		// The shader never uses geometric wavelengths below 360 m.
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
		self.water.id().with_suffix(":water-visual-v3-adaptive-v1")
	}

	fn custom_vertex_attributes(&self) -> &'static [bevy::mesh::MeshVertexAttribute] {
		&[ATTRIBUTE_WATER_REST, ATTRIBUTE_WATER_FLOW, ATTRIBUTE_WATER_BODY]
	}
}
impl MeshBuilder for WaterMesh {
	fn build_mesh_impl(&self, chunk: &CascadeChunk) -> Option<Mesh> {
		let grid = if self.water.volume_terrain { None } else { self.water.terrain.grid(chunk) };
		let (mut mesh, columns) = if let Some(grid) = grid {
			let (mesh, columns) = grid.water(&self.water, chunk)?;
			(mesh, Some(columns))
		} else {
			(self.water.cpu_chunk_mesh(chunk, &CpuShotOptions::default())?, None)
		};
		let VertexAttributeValues::Float32x3(positions) =
			mesh.attribute(Mesh::ATTRIBUTE_POSITION)?
		else {
			return None;
		};
		let extent = chunk.extent_vec();
		let pitch = extent.x.max(extent.z) / (chunk.resolution() as f32);
		let mut rests = Vec::with_capacity(positions.len());
		let mut flows = Vec::with_capacity(positions.len());
		let mut bodies = Vec::with_capacity(positions.len());
		// CpuShot shares vertices within a cube, not across neighboring cubes.
		// A flat 32² patch therefore has 4096 vertices but only 33² XZ samples.
		// Memoize exact query inputs for this build only (including dry results).
		// No quantization, cross-cell state, or iteration-dependent output.
		let mut surface_samples = if columns.is_none() {
			HashMap::with_capacity(positions.len().min((chunk.resolution() + 1).pow(2)))
		} else {
			HashMap::new()
		};
		for (i, position) in positions.iter().enumerate() {
			let local = Vec3::from_array(*position);
			let world = local + chunk.origin;
			let sample = if let Some(columns) = &columns {
				columns[i].map(|column| self.water.surface_for_column(world.x, world.z, column))
			} else {
				*surface_samples
					.entry((world.x.to_bits(), world.z.to_bits()))
					.or_insert_with(|| self.water.surface_at(world.x, world.z))
			};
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
				assert_eq!(WaterMesh::edge_envelope(Vec3::new(0.0, 0.0, z), extent, 5.0), 0.0);
				assert_eq!(WaterMesh::edge_envelope(Vec3::new(fine, 0.0, z), extent, 80.0), 0.0);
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
			// A rectangular chunk exercises shared CpuShot cube corners.
			extent: Some(Vec3::new(64.0, 80.0, 48.0)),
			res_2: 3,
			..default()
		};
		let mesh = builder.build_mesh(&chunk).ok_or_else(|| anyhow::anyhow!("water mesh"))?;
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
		assert_eq!(WaterMesh::edge_envelope(Vec3::splat(500.0), Vec3::splat(1000.0), 100.0), 0.0);
		Ok(())
	}
	/// Production HCSG and extraction cost at the seed-71 regional lake used by the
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

		let seed = 71;
		let center = Vec3::new(100_108., -556., 85_628.);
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
			let reference = render_item::sdf::cpu_shot::CpuShotBuilder::new(terrain.sdf.clone())
				.with_wall_faces(terrain.wall_faces)
				.build_mesh(&chunk)
				.ok_or_else(|| anyhow::anyhow!("missing terrain reference"))?;
			eprintln!("generated_lake_mesh cell_size={cell_size} variant=terrain_cpu elapsed_us={} vertices={}", start.elapsed().as_micros(), reference.count_vertices());
			drop(reference);
			let start = Instant::now();
			let terrain_mesh = terrain
				.mesh_builder()
				.build_mesh(&chunk)
				.ok_or_else(|| anyhow::anyhow!("generated terrain mesh empty"))?;
			eprintln!("generated_lake_mesh cell_size={cell_size} variant=terrain elapsed_us={} vertices={} vertex_bytes={} index_bytes={} bytes_per_vertex={}", start.elapsed().as_micros(), terrain_mesh.count_vertices(), terrain_mesh.get_vertex_buffer_size(), terrain_mesh.get_index_buffer_bytes().map_or(0,|v|v.len()), terrain_mesh.get_vertex_size());
			drop(terrain_mesh);
			let grid = terrain
				.sdf
				.terrain()
				.grid(&chunk)
				.ok_or_else(|| anyhow::anyhow!("missing adaptive grid"))?;
			eprintln!(
				"generated_lake_mesh cell_size={cell_size} grid_samples={}",
				grid.elevation_samples
			);

			// Alternate order to avoid giving either variant the first allocation /
			// instruction-cache warmup on both samples. Both build actual geometry;
			// both paths include the same visual channels.
			for trial in 0..2 {
				for adaptive in [trial == 1, trial == 0] {
					let start = Instant::now();
					let mut model = water.sdf.clone();
					model.volume_terrain = !adaptive;
					let mesh = WaterMesh::new(model)
						.build_mesh(&chunk)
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
					anyhow::ensure!(
						wet_vertices > 0,
						"fixture must contain actual exposed water at {cell:?}"
					);
					eprintln!("generated_lake_mesh cell_size={cell_size} variant={} trial={trial} elapsed_us={} vertices={} unique_xz_samples={unique_xz_samples} wet_vertices={wet_vertices} vertex_bytes={} index_bytes={} bytes_per_vertex={}", if adaptive { "water_adaptive" } else { "water_cpu" }, elapsed.as_micros(), mesh.count_vertices(), mesh.get_vertex_buffer_size(), mesh.get_index_buffer_bytes().map_or(0,|v|v.len()), mesh.get_vertex_size());
					black_box(mesh);
				}
			}
		}
		Ok(())
	}
}
