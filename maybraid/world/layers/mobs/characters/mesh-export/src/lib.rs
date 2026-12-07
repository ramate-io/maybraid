//! Assemble a character in-process and write a Wavefront OBJ with per-component textures,
//! or re-bind a painted export OBJ onto the live skinned part meshes.

pub(crate) mod export;
pub(crate) mod obj_text;
pub(crate) mod painted;
pub(crate) mod skin;
pub(crate) mod texture;
pub(crate) mod uv;
pub(crate) mod validate;

pub use texture::DEFAULT_TEXTURE_RESOLUTION;
