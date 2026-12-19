//! The two spare words of each wood descriptor hold unit ring guides.
//! Ten bits per component keep them finite and avoid another buffer read.
use bevy::math::Vec3;
use vegetation_shaders::wesl::{stable_frame, LocalFrame};

use crate::BranchDescriptor;

fn pack(v: Vec3) -> u32 {
	let q = ((v.clamp(Vec3::NEG_ONE, Vec3::ONE) + Vec3::ONE) * 511.).round().as_uvec3();
	q.x | (q.y << 10) | (q.z << 20)
}

fn unpack(word: u32) -> Vec3 {
	Vec3::new((word & 1023) as f32, ((word >> 10) & 1023) as f32, (word >> 20) as f32)
		- Vec3::splat(511.)
}

fn project(axis: Vec3, reference: Vec3) -> Vec3 {
	let projected = reference - axis * reference.dot(axis);
	if projected.length_squared() < 1e-5 {
		stable_frame(axis, Vec3::Y).across
	} else {
		projected.normalize()
	}
}

impl BranchDescriptor {
	/// Project the inherited direction onto this section and carry it to
	/// the tip. A continuation inherits the exact same packed reference.
	pub fn transport_guide(&mut self) {
		let start = self.tangent_start.normalize_or(Vec3::Y);
		let end = self.tangent_end.normalize_or(start);
		let across = if self.guide_start == 0 {
			stable_frame(start, Vec3::Y).across
		} else {
			project(start, unpack(self.guide_start))
		};
		if self.guide_start == 0 || unpack(self.guide_start).normalize().dot(start).abs() > 0.01 {
			self.guide_start = pack(across);
		}
		let facing = project(end, across);
		self.guide_end = pack(facing);
	}

	pub(crate) fn ring_frame(self, tangent: Vec3, t: f32) -> LocalFrame {
		if self.guide_start == 0 {
			return stable_frame(tangent, Vec3::Y);
		}
		let along = tangent.normalize_or(Vec3::Y);
		let across = project(along, unpack(self.guide_start).lerp(unpack(self.guide_end), t));
		LocalFrame { along, across, facing: across.cross(along) }
	}
}
