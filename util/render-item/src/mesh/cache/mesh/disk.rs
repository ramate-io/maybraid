use crate::mesh::IdentifiedMesh;
use bevy::mesh::{MeshDeserializer, SerializedMesh};
use bevy::prelude::*;
use chunk::cascade::CascadeChunk;
use std::fmt::Debug;
use std::fs;
use std::path::PathBuf;

use bevy::mesh::Mesh;
use lz4_flex::{compress_prepend_size, decompress_size_prepended};
use std::hash::DefaultHasher;
use std::hash::{Hash, Hasher};
use std::time::SystemTime;

#[derive(Debug, Clone)]
pub struct DiskMeshCache<T: Clone + IdentifiedMesh> {
	max_cached_meshes: usize,
	cache_dir: PathBuf,
	__marker: std::marker::PhantomData<T>,
}

impl<T: Clone + IdentifiedMesh> DiskMeshCache<T> {
	const DEFAULT_MAX_CACHED_MESHES: usize = 100;
	const DEFAULT_CACHE_DIR: &str = ".maybraid/mesh-cache";

	pub fn try_new(cache_dir: PathBuf, max_cached_meshes: usize) -> Result<Self, std::io::Error> {
		fs::create_dir_all(&cache_dir)?;
		Ok(Self { cache_dir, max_cached_meshes, __marker: std::marker::PhantomData })
	}

	pub fn try_default() -> Result<Self, std::io::Error> {
		Self::try_new(PathBuf::from(Self::DEFAULT_CACHE_DIR), Self::DEFAULT_MAX_CACHED_MESHES)
	}

	pub fn base_filename_for_cascade_chunk(
		&self,
		identified_mesh: &T,
		cascade_chunk: &CascadeChunk,
	) -> String {
		let name_string = format!("{:?}_{:?}", identified_mesh.id(), cascade_chunk);
		let mut hasher = DefaultHasher::new();
		name_string.hash(&mut hasher);
		let hash = hasher.finish();
		format!("{:x}", hash)
	}

	pub fn value_string_for_cascade_chunk(
		&self,
		identified_mesh: &T,
		cascade_chunk: &CascadeChunk,
	) -> String {
		format!("{:?}_{:?}", identified_mesh.id(), cascade_chunk).to_string()
	}

	pub fn mesh_filename_for_cascade_chunk(
		&self,
		identified_mesh: &T,
		cascade_chunk: &CascadeChunk,
	) -> String {
		format!("{}.mesh", self.base_filename_for_cascade_chunk(identified_mesh, cascade_chunk),)
	}

	pub fn value_filename_for_cascade_chunk_mesh(
		&self,
		identified_mesh: &T,
		cascade_chunk: &CascadeChunk,
	) -> String {
		format!("{}.value", self.base_filename_for_cascade_chunk(identified_mesh, cascade_chunk))
			.to_string()
	}

	pub fn path_for_cascade_chunk_mesh(
		&self,
		identified_mesh: &T,
		cascade_chunk: &CascadeChunk,
	) -> PathBuf {
		let version = env!("CARGO_PKG_VERSION");
		self.cache_dir
			.join(version)
			.join(std::any::type_name::<T>())
			.join(self.mesh_filename_for_cascade_chunk(identified_mesh, cascade_chunk))
	}

	pub fn path_for_cascade_chunk_value(
		&self,
		identified_mesh: &T,
		cascade_chunk: &CascadeChunk,
	) -> PathBuf {
		let version = env!("CARGO_PKG_VERSION");
		self.cache_dir
			.join(version)
			.join(std::any::type_name::<T>())
			.join(self.value_filename_for_cascade_chunk_mesh(identified_mesh, cascade_chunk))
	}

	pub fn save_mesh(&self, identified_mesh: &T, mesh: &Mesh, cascade_chunk: &CascadeChunk) {
		let cache_path = self.path_for_cascade_chunk_mesh(identified_mesh, cascade_chunk);
		let mesh = mesh.clone();
		let cache_dir = self.cache_dir.clone();
		let max_cached_meshes = self.max_cached_meshes;
		let type_name = std::any::type_name::<T>();

		// Serialization, compression, and filesystem writes can be several
		// milliseconds for terrain meshes. Keep them off the Update schedule.
		if let Some(pool) = bevy::tasks::IoTaskPool::try_get() {
			pool.spawn(async move {
				Self::write_mesh(cache_path, mesh, cache_dir, max_cached_meshes, type_name);
			})
			.detach();
		} else {
			Self::write_mesh(
				cache_path,
				mesh,
				self.cache_dir.clone(),
				self.max_cached_meshes,
				type_name,
			);
		}
	}

	/// Save inline on an I/O worker. Callers own the concurrency bound.
	pub(crate) fn save_mesh_blocking(
		&self,
		identified_mesh: &T,
		mesh: &Mesh,
		cascade_chunk: &CascadeChunk,
	) {
		let cache_path = self.path_for_cascade_chunk_mesh(identified_mesh, cascade_chunk);
		Self::write_mesh(
			cache_path,
			mesh.clone(),
			self.cache_dir.clone(),
			self.max_cached_meshes,
			std::any::type_name::<T>(),
		);
	}

	fn write_mesh(
		cache_path: PathBuf,
		mesh: Mesh,
		cache_dir: PathBuf,
		max_cached_meshes: usize,
		type_name: &'static str,
	) {
		if let Some(parent) = cache_path.parent() {
			if let Err(err) = fs::create_dir_all(parent) {
				log::warn!("Failed to create mesh cache directory {:?}: {}", parent, err);
				return;
			}
		}

		let serialized = SerializedMesh::from_mesh(mesh);

		let raw = match bincode::serialize(&serialized) {
			Ok(bytes) => bytes,
			Err(_) => return, // cache-only; fail silently
		};

		let compressed = compress_prepend_size(&raw);

		if let Err(err) = fs::write(&cache_path, compressed) {
			log::warn!("Failed to write mesh cache {:?}: {}", cache_path, err);
			return;
		}
		Self::evict_oldest_in(cache_dir, max_cached_meshes, type_name);
	}

	pub fn load_mesh(&self, identified_mesh: &T, cascade_chunk: &CascadeChunk) -> Option<Mesh> {
		// The mesh path hashes both the mesh id and normalized chunk. A second
		// companion-file read only guarded against a 64-bit hash collision while
		// adding synchronous I/O to every first handle miss.
		let cache_path = self.path_for_cascade_chunk_mesh(identified_mesh, cascade_chunk);

		let compressed = fs::read(cache_path).ok()?;
		let raw = decompress_size_prepended(&compressed).ok()?;

		let serialized: SerializedMesh = bincode::deserialize(&raw).ok()?;
		let mut deserializer = MeshDeserializer::new();
		let attributes = identified_mesh.custom_vertex_attributes();
		for attribute in attributes {
			deserializer.add_custom_vertex_attribute(attribute.name, *attribute);
		}
		let mesh = deserializer.deserialize(serialized);
		// Old/incomplete entries must regenerate, never publish a mesh whose
		// material cannot specialize its vertex layout. Existing cache bytes
		// already contain custom channels, so no format/key migration is needed.
		attributes
			.iter()
			.all(|attribute| {
				mesh.attribute(*attribute).is_some_and(|values| {
					bevy::render::render_resource::VertexFormat::from(values) == attribute.format
				})
			})
			.then_some(mesh)
	}

	pub fn evict_oldest_cached_meshes(&self) {
		Self::evict_oldest_in(
			self.cache_dir.clone(),
			self.max_cached_meshes,
			std::any::type_name::<T>(),
		);
	}

	fn evict_oldest_in(cache_dir: PathBuf, max_cached_meshes: usize, type_name: &'static str) {
		let cache_root = cache_dir.join(env!("CARGO_PKG_VERSION")).join(type_name);
		let entries = match fs::read_dir(&cache_root) {
			Ok(e) => e,
			Err(_) => return,
		};

		let mut files: Vec<(PathBuf, SystemTime)> = entries
			.filter_map(|entry| {
				let entry = entry.ok()?;
				let meta = entry.metadata().ok()?;
				let modified = meta.modified().ok()?;
				Some((entry.path(), modified))
			})
			.collect();

		if files.len() <= max_cached_meshes {
			return;
		}

		// Oldest first
		files.sort_by_key(|(_, time)| *time);

		let to_remove = files.len().saturating_sub(max_cached_meshes);
		for (path, _) in files.into_iter().take(to_remove) {
			let _ = fs::remove_file(&path);
		}
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::{
		asset::RenderAssetUsages,
		mesh::{Indices, MeshVertexAttribute, PrimitiveTopology},
		render::render_resource::VertexFormat,
	};

	const REST: MeshVertexAttribute =
		MeshVertexAttribute::new("TestWaterRest", 0x57415400, VertexFormat::Float32x4);
	const FLOW: MeshVertexAttribute =
		MeshVertexAttribute::new("TestWaterFlow", 0x57415401, VertexFormat::Float32x4);
	const BODY: MeshVertexAttribute =
		MeshVertexAttribute::new("TestWaterBody", 0x57415402, VertexFormat::Float32);

	#[derive(Clone)]
	struct WaterChannels;
	impl IdentifiedMesh for WaterChannels {
		fn id(&self) -> crate::mesh::MeshId {
			crate::mesh::MeshId::new("custom-attribute-roundtrip".into())
		}
		fn custom_vertex_attributes(&self) -> &'static [MeshVertexAttribute] {
			&[REST, FLOW, BODY]
		}
	}

	struct TestDirectory(PathBuf);
	impl TestDirectory {
		fn new() -> anyhow::Result<Self> {
			let nonce = SystemTime::now().duration_since(SystemTime::UNIX_EPOCH)?.as_nanos();
			let path = std::env::temp_dir()
				.join(format!("maybraid-mesh-roundtrip-{}-{nonce}", std::process::id()));
			fs::create_dir(&path)?;
			Ok(Self(path))
		}
	}
	impl Drop for TestDirectory {
		fn drop(&mut self) {
			let _ = fs::remove_dir_all(&self.0);
		}
	}

	#[test]
	fn disk_roundtrip_preserves_custom_vertex_channels() -> anyhow::Result<()> {
		let directory = TestDirectory::new()?;
		let cache = DiskMeshCache::try_new(directory.0.clone(), 4)?;
		let chunk = CascadeChunk::unit_chunk();
		let mut mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
		mesh.insert_attribute(
			Mesh::ATTRIBUTE_POSITION,
			vec![[0.0, 0.0, 0.0], [1.0, 0.0, 0.0], [0.0, 0.0, 1.0]],
		);
		mesh.insert_attribute(
			REST,
			vec![[0.0, 1.0, 0.0, 3.0], [0.0, 1.0, 0.0, 4.0], [0.0, 1.0, 0.0, 5.0]],
		);
		mesh.insert_attribute(FLOW, vec![[2.0, 0.25, 0.7, 1.0]; 3]);
		mesh.insert_attribute(BODY, vec![42.0; 3]);
		mesh.insert_indices(Indices::U32(vec![0, 1, 2]));
		cache.save_mesh_blocking(&WaterChannels, &mesh, &chunk);
		drop(cache);
		// A fresh cache object must restore the persisted file, not live assets.
		let reloaded_cache = DiskMeshCache::try_new(directory.0.clone(), 4)?;
		let restored = reloaded_cache
			.load_mesh(&WaterChannels, &chunk)
			.ok_or_else(|| anyhow::anyhow!("disk mesh missing"))?;
		assert_eq!(restored.primitive_topology(), mesh.primitive_topology());
		assert_eq!(restored.get_index_buffer_bytes(), mesh.get_index_buffer_bytes());
		assert_eq!(restored.attributes().count(), mesh.attributes().count());
		for (attribute, values) in mesh.attributes() {
			assert_eq!(restored.attribute(*attribute), Some(values));
		}
		assert_eq!(restored.get_vertex_size(), mesh.get_vertex_size());
		Ok(())
	}

	#[test]
	fn disk_entry_missing_required_channel_is_a_cache_miss() -> anyhow::Result<()> {
		let directory = TestDirectory::new()?;
		let cache = DiskMeshCache::try_new(directory.0.clone(), 4)?;
		let chunk = CascadeChunk::unit_chunk();
		let mut old_mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
		old_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, 0.0]; 3]);
		cache.save_mesh_blocking(&WaterChannels, &old_mesh, &chunk);
		assert!(cache.load_mesh(&WaterChannels, &chunk).is_none());
		Ok(())
	}
	#[test]
	fn disk_entry_with_wrong_custom_format_is_a_cache_miss() -> anyhow::Result<()> {
		let directory = TestDirectory::new()?;
		let cache = DiskMeshCache::try_new(directory.0.clone(), 4)?;
		let chunk = CascadeChunk::unit_chunk();
		let mut old_mesh = Mesh::new(PrimitiveTopology::TriangleList, RenderAssetUsages::default());
		old_mesh.insert_attribute(Mesh::ATTRIBUTE_POSITION, vec![[0.0, 0.0, 0.0]; 3]);
		old_mesh.insert_attribute(
			MeshVertexAttribute { format: VertexFormat::Float32x2, ..REST },
			vec![[0.0, 1.0]; 3],
		);
		old_mesh.insert_attribute(FLOW, vec![[0.0; 4]; 3]);
		old_mesh.insert_attribute(BODY, vec![42.0; 3]);
		cache.save_mesh_blocking(&WaterChannels, &old_mesh, &chunk);
		assert!(cache.load_mesh(&WaterChannels, &chunk).is_none());
		Ok(())
	}
}
