//! Run the controller's single-hit ground probes in parallel for Kin hunters.
//! Avian still updates the world-space caster pose and steps every body.
use avian3d::{
	collider_tree::ColliderTrees,
	prelude::{ShapeCastConfig, ShapeCaster, ShapeHits, SpatialQuery, SpatialQuerySystems},
};
use bevy::prelude::*;

#[derive(Component, Default)]
pub(super) struct CrowdCast {
	deferred: bool,
}

pub(super) fn install(app: &mut App) {
	app.add_systems(
		FixedPostUpdate,
		(
			defer_ground_casts
				.after(bevy::transform::TransformSystems::Propagate)
				.before(SpatialQuerySystems),
			cast_ground.after(SpatialQuerySystems),
		)
			.run_if(resource_exists::<ColliderTrees>),
	);
}

// Keep the controller's caster as the source of truth, including replacement
// hulls from stance changes. Leave disabled and multi-hit casters alone.
fn defer_ground_casts(mut probes: Query<(&mut ShapeCaster, &mut CrowdCast)>) {
	for (mut caster, mut pending) in &mut probes {
		pending.deferred = caster.enabled && caster.max_hits == 1;
		if pending.deferred {
			caster.enabled = false;
		}
	}
}

fn cast_ground(
	time: Res<Time<Fixed>>,
	spatial: SpatialQuery,
	mut probes: Query<(Entity, &CrowdCast, &mut ShapeCaster, &mut ShapeHits)>,
) {
	// The controller reads ShapeHits in Update. Only the final FixedPostUpdate
	// survives to that read. Frames with no fixed tick retain the last result.
	let last = time.overstep() < time.timestep();
	let cast = |(entity, pending, mut caster, mut hits): (
		Entity,
		&CrowdCast,
		Mut<ShapeCaster>,
		Mut<ShapeHits>,
	)| {
		if !pending.deferred {
			return;
		}
		caster.enabled = true;
		if !last {
			return;
		}
		if caster.ignore_self {
			caster.query_filter.excluded_entities.insert(entity);
		} else {
			caster.query_filter.excluded_entities.remove(&entity);
		}
		let config = ShapeCastConfig {
			max_distance: caster.max_distance,
			target_distance: caster.target_distance,
			compute_contact_on_penetration: caster.compute_contact_on_penetration,
			ignore_origin_penetration: caster.ignore_origin_penetration,
		};
		let hit = spatial.cast_shape_predicate(
			&caster.shape,
			caster.global_origin(),
			caster.global_shape_rotation(),
			caster.global_direction(),
			&config,
			&caster.query_filter,
			&|_| true,
		);
		hits.0.clear();
		hits.0.extend(hit);
	};
	// Dispatching worker tasks is wasteful for one or two packs, and on
	// intermediate steps where the only work is re-enabling the caster.
	if !last || probes.iter().len() < 32 {
		probes.iter_mut().for_each(cast);
	} else {
		probes.par_iter_mut().for_each(cast);
	}
}

/// A single contact can cross several triangle edges per step. The resulting
/// normal changes are magnified at the tips of long tails and snouts. Keep
/// the support frame and airborne blend on the heading across draw changes,
/// never feed the filtered result back to the motor or its shape casts.
#[derive(Default)]
pub(super) struct VisualSupport {
	up: Vec3,
	contact: f32,
	unsupported_secs: f32,
}

impl VisualSupport {
	pub(super) fn follow(&mut self, normal: Vec3, grounded: bool, dt: f32) -> (Vec3, f32) {
		// Preserve the last complete support frame over brief cast gaps at
		// triangle seams. A sustained departure still blends into the air pose.
		let supported = grounded && normal.is_finite() && normal.y > 0.1;
		if supported {
			self.unsupported_secs = 0.;
		} else {
			self.unsupported_secs += dt.max(0.);
			if self.up != Vec3::ZERO && self.unsupported_secs < 0.055 {
				return (self.up, self.contact);
			}
		}
		let measured = if supported { normal.normalize_or_zero() } else { Vec3::Y };
		let contact = f32::from(supported);
		if self.up == Vec3::ZERO {
			self.up = measured;
			self.contact = contact;
		} else if dt > 0. && (self.up != measured || self.contact != contact) {
			let blend = 1. - (-dt * 13.).exp();
			self.up = self.up.lerp(measured, blend).normalize_or_zero();
			self.contact += (contact - self.contact) * blend;
			if self.up.abs_diff_eq(measured, 0.0001) {
				self.up = measured;
			}
			if (contact - self.contact).abs() < 0.0001 {
				self.contact = contact;
			}
		}
		(self.up, self.contact)
	}
}
