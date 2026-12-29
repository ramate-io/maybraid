use avian3d::prelude::SpatialQueryFilter;
use bevy::prelude::*;
use lod_avian::{DistantHit, GameplayQuery};

/// Skip this much of a segment so an eye clipped into nearby geometry does not
/// report an immediate obstruction.
pub const RAY_ORIGIN_SKIP: f32 = 0.12;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SegmentVisibility {
	Clear,
	Blocked,
	/// No proof of sight or cover while source geometry is unresolved.
	Pending,
}

/// Whether a finite segment is known to have no blocking hit under `filter`.
pub fn clear_segment(
	start: Vec3,
	end: Vec3,
	spatial: &GameplayQuery,
	filter: &SpatialQueryFilter,
) -> bool {
	segment_visibility(start, end, spatial, filter) == SegmentVisibility::Clear
}

/// Avian's `solid` is false so a start point already inside geometry is not
/// treated as an immediate hit. The next surface along the segment still blocks.
pub fn segment_visibility(
	start: Vec3,
	end: Vec3,
	spatial: &GameplayQuery,
	filter: &SpatialQueryFilter,
) -> SegmentVisibility {
	let delta = end - start;
	let distance = delta.length();
	if distance <= RAY_ORIGIN_SKIP + 1e-4 {
		return SegmentVisibility::Clear;
	}
	let Ok(direction) = Dir3::new(delta) else {
		return SegmentVisibility::Clear;
	};
	let origin = start + *direction * RAY_ORIGIN_SKIP;
	let remain = distance - RAY_ORIGIN_SKIP;
	match spatial.cast_ray(origin, direction, remain, false, filter) {
		Some(DistantHit::Pending { .. }) => SegmentVisibility::Pending,
		Some(DistantHit::Solid { distance, .. }) if distance < remain - 0.05 => {
			SegmentVisibility::Blocked
		}
		_ => SegmentVisibility::Clear,
	}
}
