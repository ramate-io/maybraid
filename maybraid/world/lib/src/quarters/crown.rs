//! Presentation hooks for the Crown of the Ridge.
use super::*;
use avian3d::prelude::{Collider, RigidBody};
use lod_avian::PhysicsInteractionLayer;
use urbanization_developments::quarters::{CrownForm, CrownRamp, Housing};

pub(super) fn tread(q: &Quarter, part: &Instance) -> bool {
	CrownRamp::carries(q, part)
}

/// One smooth ramp per flight, so walkers climb an even grade both ways.
pub(super) fn collision(commands: &mut Commands, q: &Quarter, owner: Entity) {
	let shapes: Vec<_> = q
		.ramps
		.iter()
		.filter_map(|r| {
			let d = r.b - r.a;
			let dir = d.try_normalize()?;
			let right = Vec3::Y.cross(dir).try_normalize()?;
			let up = dir.cross(right);
			let rotation = Quat::from_mat3(&Mat3::from_cols(right, up, dir));
			Some((
				r.a.midpoint(r.b) - up * 0.15,
				rotation,
				Collider::cuboid(r.width, 0.3, d.length()),
			))
		})
		.collect();
	if !shapes.is_empty() {
		commands.spawn((
			ChildOf(owner),
			Transform::IDENTITY,
			RigidBody::Static,
			PhysicsInteractionLayer::fixed_layers(),
			Collider::compound(shapes),
		));
	}
}

/// Admission and retention distances for full detail.
pub(super) fn reach(kind: QuarterKind) -> (f32, f32) {
	match kind {
		QuarterKind::Housing(Housing::Crown(block)) => match block.form {
			CrownForm::Summit | CrownForm::TowerHill => (110., 140.),
			_ => (90., 118.),
		},
		_ => (79., 105.),
	}
}
