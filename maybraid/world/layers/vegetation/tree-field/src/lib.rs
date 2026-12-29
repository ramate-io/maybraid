//! GPU-driven tree canopies: trunk, limbs, branch skeleton, and layered foliage.
//!
//! CPU patches own compact plant / branch / leaf descriptors. Compute selects
//! stable LOD subsets (topology-preserving prune), then wood tubes and layered
//! teardrop canopy cards are generated in the vertex shader.
//!
//! Shared math lives in [`vegetation_shaders::wesl`]. Patch lifecycle, buffers,
//! and visibility follow [`vegetation_grass_field`]. Recipes stay in this crate.

mod backend;
mod bounds;
mod catalog;
mod deform;
mod diagnostics;
mod field;
#[rustfmt::skip]
mod foliage_kits;
mod gpu;
mod host;
mod junction;
mod layout;
mod patch;
mod plugin;
mod pose;
mod recipe;
mod select;
mod shaders;
mod template;
mod topology;

pub use backend::TreeGpuReadiness;
pub use bounds::TreeBounds;
pub use catalog::{CatalogUpload, TreeCatalogOp, TreeCatalogOps, TreeGroveCatalog};
pub use deform::MAX_ATTACH_HOPS;
pub use diagnostics::{
	TreeDescriptorMemory, TreeFieldStats, TreeGpuDiagnostics, TreeGpuSnapshot, TreeViewBufferStats,
};
/// Resident descriptor slots provisioned for each of the world wood and foliage streams.
pub const OWNER_DESCRIPTOR_CAPACITY: u32 = 262_144;

pub use field::{TreeField, TreeFieldSettings, TreeGroveLodOverride};
pub use gpu::{requested_world_tree_mode, supports_world_tree_field};
pub use host::TreePatchLod;
pub use layout::{
	BranchDescriptor, LeafCloseStyle, LeafDescriptor, PalmFrondParameters, PlantDescriptor,
	TreePatchHeader, WoodLod, BRANCH_DESCRIPTOR_STRIDE, HANGING_LOCAL_MAX, HANGING_LOCAL_MIN,
	LEAF_DESCRIPTOR_STRIDE, LEAF_GEOMETRY_BALL, LEAF_GEOMETRY_FROND_SEGMENT,
	LEAF_GEOMETRY_FROND_TIP, LEAF_GEOMETRY_HANGING, LEAF_GEOMETRY_LAYERED_BALL,
	LEAF_GEOMETRY_PALM_FROND, MAX_PALM_LEAFLET_PAIRS, PARENT_NONE, PLANT_DESCRIPTOR_STRIDE,
	TREE_LOD_COUNT, TREE_LOD_FAR, TREE_LOD_MID, TREE_LOD_NEAR,
};
pub use patch::{TreePatch, TreeSample};
pub use plugin::{collect_catalog_ops, TreeFieldPlugin, TreeGrove};
pub use pose::{TreePose, TreePoses};
pub use recipe::{TreeForm, TreeRecipe};
pub use select::{CompactedTreeLists, TreeSelector};
pub use template::{LeafTemplate, WoodTemplate};
pub use topology::{
	CanopyLayer, TreePlant, MAX_BRANCHES_PER_PLANT, MAX_BRANCH_DEPTH, MAX_LEAVES_PER_PLANT,
};
pub use vegetation_grass_field::{
	GrassGpuCapability, GrassGpuMode, GroveEncodeStats, GroveId, WorldFrustum, ADMISSION_BUDGET,
};
pub use vegetation_shaders::wesl::{GrassViewUniform, VegetationPalette};

/// Workgroup size for the selection compute passes.
pub const SELECT_WORKGROUP: u32 = 64;
