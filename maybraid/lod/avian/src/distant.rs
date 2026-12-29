//! Fixed geometry outside the resident Avian set. The application owns the
//! spatial index and publishes it independently of visual and collider LOD.

use std::sync::Arc;

use avian3d::prelude::{SpatialQuery, SpatialQueryFilter};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;

use crate::PhysicsInteractionLayer;

/// First obstruction in world space. Distances measure travel of the ray origin
/// or sphere center along the query direction.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum DistantHit {
	/// A real surface. Its entity may be a shared, non-damageable impact target.
	Solid { distance: f32, normal: Vec3, entity: Entity },
	/// First possible obstruction in unresolved space. Stop here, even on a
	/// tie with a solid hit. Never emit an impact or certify visibility / cover.
	Pending { distance: f32 },
}

impl DistantHit {
	pub fn distance(self) -> f32 {
		match self {
			Self::Solid { distance, .. } | Self::Pending { distance } => distance,
		}
	}
}

pub trait DistantQuery: Send + Sync + 'static {
	/// Return the nearest obstruction in [0, distance], including initial
	/// overlap. A zero radius casts a ray. Return None only for a clear path.
	fn cast(&self, origin: Vec3, direction: Dir3, distance: f32, radius: f32)
		-> Option<DistantHit>;
}

#[derive(Resource)]
pub struct DistantGeometry(pub Arc<dyn DistantQuery>);

/// Avian plus an optional source of nonresident fixed geometry.
#[derive(SystemParam)]
pub struct GameplayQuery<'w, 's> {
	pub spatial: SpatialQuery<'w, 's>,
	pub distant: Option<Res<'w, DistantGeometry>>,
}

impl GameplayQuery<'_, '_> {
	/// Restrict the distant lookup to the segment in front of the nearest
	/// Avian result. `solid` controls Avian's treatment of initial overlaps.
	pub fn cast_ray(
		&self,
		origin: Vec3,
		direction: Dir3,
		distance: f32,
		solid: bool,
		filter: &SpatialQueryFilter,
	) -> Option<DistantHit> {
		let resident =
			self.spatial.cast_ray(origin, direction, distance, solid, filter).map(|hit| {
				DistantHit::Solid { distance: hit.distance, normal: hit.normal, entity: hit.entity }
			});
		let Some(index) = &self.distant else { return resident };
		if !filter.mask.has_all(PhysicsInteractionLayer::Fixed) {
			return resident;
		}
		let limit = resident.map_or(distance, DistantHit::distance);
		match index.0.cast(origin, direction, limit, 0.0) {
			Some(DistantHit::Solid { entity, distance, .. })
				if filter.excluded_entities.contains(&entity)
					|| resident.is_some_and(|hit| hit.distance() <= distance) =>
			{
				resident
			}
			other => other.or(resident),
		}
	}
}

/// Optional secondary fixed geometry, composed once when the main index
/// publishes. A closer unresolved region still wins ties with a solid hit.
#[derive(Resource)]
pub struct DistantDetail(pub Arc<dyn DistantQuery>);

struct Joined(Arc<dyn DistantQuery>, Arc<dyn DistantQuery>);

impl DistantGeometry {
	pub fn with_detail(primary: Arc<dyn DistantQuery>, detail: Option<&DistantDetail>) -> Self {
		match detail {
			None => Self(primary),
			Some(other) => Self(Arc::new(Joined(primary, other.0.clone()))),
		}
	}
}

impl DistantQuery for Joined {
	fn cast(
		&self,
		origin: Vec3,
		direction: Dir3,
		distance: f32,
		radius: f32,
	) -> Option<DistantHit> {
		let first = self.0.cast(origin, direction, distance, radius);
		let limit = first.map_or(distance, DistantHit::distance);
		match self.1.cast(origin, direction, limit, radius) {
			Some(hit)
				if first.is_none()
					|| hit.distance() < limit
					|| matches!(hit, DistantHit::Pending { .. }) =>
			{
				Some(hit)
			}
			_ => first,
		}
	}
}
