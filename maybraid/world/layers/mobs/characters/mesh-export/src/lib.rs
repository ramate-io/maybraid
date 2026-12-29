//! Assemble a character in-process and write a Wavefront OBJ with per-component textures,
//! or re-bind a painted export OBJ onto the live skinned part meshes.

pub mod export;
pub mod painted;
pub mod texture;

pub(crate) mod obj_text;
pub(crate) mod skin;
pub(crate) mod uv;
pub(crate) mod validate;

pub use texture::DEFAULT_TEXTURE_RESOLUTION;
