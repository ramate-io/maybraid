//! Sequential Parade blasts. The parent attack owns the line telegraph; each
//! explosion is a concurrent [`crate::PARADE_BLAST`] on [`attacks::HazardOrigin::Emission`].

use attacks::{AttackInstance, AttackStage, AttackSystems, BeginAttack};
use avian3d::prelude::{Sensor, SpatialQuery};
use bevy::ecs::system::SystemParam;
use bevy::prelude::*;
use damage::Health;
use lod_avian::PhysicsInteractionLayer;

use crate::{
	canonical_attack_id, summon_attack_id, BikanwardaAttackParams, ParadeParams, PARADE,
	PARADE_BLAST,
};

/// How far the parent Parade has walked its authored blast list.
#[derive(Component, Clone, Copy, Debug)]
pub struct ParadeClock {
	pub next_index: u8,
}

pub fn parade_plugin(app: &mut App) {
	app.add_systems(
		Update,
		(attach_parade_clocks, emit_parade_blasts).chain().after(AttackSystems::Advance),
	);
}

fn attach_parade_clocks(
	instances: Query<(Entity, &AttackInstance), Without<ParadeClock>>,
	mut commands: Commands,
) {
	for (entity, instance) in &instances {
		if canonical_attack_id(instance.definition) == PARADE
			&& instance.stage == AttackStage::Execute
		{
			commands.entity(entity).insert(ParadeClock { next_index: 0 });
		}
	}
}

fn emit_parade_blasts(
	params: Res<BikanwardaAttackParams>,
	ground: ParadeGround,
	mut clocks: Query<(&AttackInstance, &mut ParadeClock)>,
	mut begins: MessageWriter<BeginAttack>,
) {
	for (instance, mut clock) in &mut clocks {
		if canonical_attack_id(instance.definition) != PARADE
			|| instance.stage != AttackStage::Execute
		{
			continue;
		}
		let parade = params.for_attack(instance.definition).parade;
		let blast = if instance.definition == PARADE {
			PARADE_BLAST
		} else {
			summon_attack_id(PARADE_BLAST)
		};
		while clock.next_index < parade.blast_count {
			let due = f32::from(clock.next_index) * parade.interval.max(0.0);
			if instance.stage_age + 1e-4 < due {
				break;
			}
			let point = ground.blast_position(
				parade,
				instance.snapshot.emission,
				instance.snapshot.direction,
				clock.next_index,
				instance.owner,
			);
			let mut begin = BeginAttack::new(instance.owner, blast)
				.with_allies(instance.allies.clone())
				.with_emission(point);
			if let Some(target) = instance.live_target {
				begin = begin.with_target(target);
			}
			begins.write(begin);
			clock.next_index = clock.next_index.saturating_add(1);
		}
	}
}

/// Use the same presented terrain for each warning and its actual blast.
#[derive(SystemParam)]
pub(crate) struct ParadeGround<'w, 's> {
	spatial: Option<SpatialQuery<'w, 's>>,
	excluded: Query<'w, 's, (), Or<(With<Sensor>, With<Health>)>>,
}

impl ParadeGround<'_, '_> {
	pub(crate) fn blast_position(
		&self,
		parade: ParadeParams,
		origin: Vec3,
		direction: Vec3,
		index: u8,
		owner: Entity,
	) -> Vec3 {
		let mut point = parade.blast_point(origin, direction, index);
		point.y = self
			.floor(point, owner)
			.or_else(|| self.floor(origin, owner))
			.unwrap_or(point.y)
			+ parade.blast_height;
		point
	}

	/// Only live Fixed support in a bounded column around the caster's height.
	fn floor(&self, point: Vec3, owner: Entity) -> Option<f32> {
		const ABOVE: f32 = 4.0;
		const BELOW: f32 = 12.0;
		let filter = PhysicsInteractionLayer::Fixed.query_filter().with_excluded_entities([owner]);
		self.spatial
			.as_ref()?
			.cast_ray_predicate(
				point + Vec3::Y * ABOVE,
				Dir3::NEG_Y,
				ABOVE + BELOW,
				true,
				&filter,
				&|entity| !self.excluded.contains(entity),
			)
			.map(|hit| point.y + ABOVE - hit.distance)
	}
}
