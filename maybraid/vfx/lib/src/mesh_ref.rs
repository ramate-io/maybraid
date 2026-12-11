//! Geometry identity independent of runtime resource allocation.
use bevy::prelude::*;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MeshRef {
	Path(String),
	Handle(Handle<Mesh>),
}

impl MeshRef {
	pub fn path(path: impl Into<String>) -> Self {
		Self::Path(path.into())
	}
	pub fn load(&self, server: &AssetServer) -> Handle<Mesh> {
		match self {
			Self::Path(path) => server.load(path.clone()),
			Self::Handle(handle) => handle.clone(),
		}
	}
	pub fn label(&self) -> String {
		match self {
			Self::Path(path) => path.clone(),
			Self::Handle(handle) => format!("mesh {:?}", handle.id()),
		}
	}
}
impl Default for MeshRef {
	fn default() -> Self {
		Self::Handle(Handle::default())
	}
}
impl From<Handle<Mesh>> for MeshRef {
	fn from(handle: Handle<Mesh>) -> Self {
		Self::Handle(handle)
	}
}
impl From<&str> for MeshRef {
	fn from(path: &str) -> Self {
		Self::path(path)
	}
}
impl From<String> for MeshRef {
	fn from(path: String) -> Self {
		Self::path(path)
	}
}
