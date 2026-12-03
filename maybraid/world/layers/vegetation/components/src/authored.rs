//! Neutral structural and analytic foliage records, before surface expansion.

use crate::Placement;
use bevy_math::{Mat4, Vec3};

/// One edge in the authoritative generated tree graph. IDs refer to source graph
/// nodes, may have gaps, and never refer to an ECS entity or render-buffer offset.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct WoodBranch {
	pub id: u32,
	/// Parent branch ID, not a vector index. Zero-length administrative edges may
	/// be skipped while walking to the nearest structural ancestor.
	pub parent: Option<u32>,
	pub start: Vec3,
	pub end: Vec3,
	pub start_radius: f32,
	pub end_radius: f32,
}

impl WoodBranch {
	pub fn transformed(mut self, placement: Placement) -> Self {
		let transform = Mat4::from_scale_rotation_translation(
			placement.scale,
			placement.rotation(),
			placement.translation,
		);
		self.start = transform.transform_point3(self.start);
		self.end = transform.transform_point3(self.end);
		let radial_scale = placement.scale.abs().max_element();
		self.start_radius *= radial_scale;
		self.end_radius *= radial_scale;
		self
	}
}

/// One complete unsampled palm rachis. The GPU evaluates
/// `origin + forward * length * t + up * (4*arch_lift*t*(1-t) - droop*t*t)`.
/// Frame vectors may include the parent's affine scale; scalar parameters stay
/// in the source's local units. No points, segments, leaves or triangles are grown.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AnalyticFrond {
	pub id: u32,
	pub seed: u32,
	pub origin: Vec3,
	pub forward: Vec3,
	pub up: Vec3,
	pub right: Vec3,
	pub length: f32,
	/// Full authored rachis width, matching `Placement::frond_segment`.
	pub width: f32,
	pub arch_lift: f32,
	pub droop: f32,
	pub twist: f32,
	pub leaflet_count: u32,
	pub leaflet_length_scale: f32,
}

impl AnalyticFrond {
	pub fn transformed(mut self, placement: Placement) -> Self {
		let transform = Mat4::from_scale_rotation_translation(
			placement.scale,
			placement.rotation(),
			placement.translation,
		);
		self.origin = transform.transform_point3(self.origin);
		self.forward = transform.transform_vector3(self.forward);
		self.up = transform.transform_vector3(self.up);
		self.right = transform.transform_vector3(self.right);
		self
	}
}
