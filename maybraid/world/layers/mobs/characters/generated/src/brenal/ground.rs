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
