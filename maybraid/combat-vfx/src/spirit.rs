//! Dissolve the settled visual while shared damage cleanup owns its lifetime.

use bevy::prelude::*;
use character_ragdoll::Corpse;
use characters::{member::PackedBody, CharacterRoot, LocomotionCapsule};
use damage::DespawnAfter;
use maybraid_session::WorldGameplayEnabled;

use crate::{CombatEffect, Passage, SpiritTint, SpiritVeil};

#[derive(Component)]
pub struct SpiritDissolveStarted;

#[derive(Component)]
pub(crate) struct CorpseSettleClock(Timer);

pub use maybraid_vfx::SPIRIT_DISSOLVE_SECS;

// Match the ragdoll solver's normal simulation window. An already-expiring
// corpse keeps its original deadline and can begin a little sooner.
const SETTLE_SECS: f32 = 1.5;
// Keep the resting pose visible through the first sweep of the brush.
#[derive(Component)]
pub(crate) struct SpiritOverlap(Entity);

const MAX_ACTIVE_DISSOLVES: usize = 12;

pub(crate) fn begin_spirit_dissolve(
	time: Res<Time>,
	gameplay: Option<Res<WorldGameplayEnabled>>,
	mut corpses: Query<
		(Entity, &ChildOf, &GlobalTransform, Option<&mut CorpseSettleClock>),
		(With<Corpse>, With<CharacterRoot>, Without<SpiritDissolveStarted>),
	>,
	queued: Query<&DespawnAfter>,
	hulls: Query<&LocomotionCapsule>,
	tints: Query<&SpiritTint>,
	effects: Query<&CombatEffect>,
	mut overlaps: Query<(Entity, &SpiritOverlap, Option<&mut PackedBody>)>,
	instances: Query<&SpiritVeil>,
	mut commands: Commands,
) {
	if gameplay.is_some_and(|gameplay| !gameplay.0) {
		return;
	}
	for (visual, overlap, packed) in &mut overlaps {
		let Ok(veil) = instances.get(overlap.0) else {
			commands.entity(visual).try_remove::<SpiritOverlap>();
			continue;
		};
		let progress = ((veil.age() - 0.14) / 0.96).clamp(0., 1.);
		// Individual rigs switch visibility under the thickest wash.
		// Crowd meshes draw a moving edge until the whole body has faded.
		let hidden = if let Some(mut surface) = packed {
			surface.dissolve = progress;
			progress >= 1.
		} else {
			progress >= 0.65
		};
		if hidden {
			commands.entity(visual).remove::<SpiritOverlap>().try_insert(Visibility::Hidden);
		}
	}
	let mut remaining = MAX_ACTIVE_DISSOLVES
		.saturating_sub(effects.iter().filter(|kind| matches!(kind, CombatEffect::Spirit)).count());
	for (visual, parent, pose, clock) in &mut corpses {
		let origin = pose.translation();
		if !origin.is_finite() {
			continue;
		}
		let Ok(despawn) = queued.get(parent.parent()) else { continue };
		let Some(mut clock) = clock else {
			commands
				.entity(visual)
				.try_insert(CorpseSettleClock(Timer::from_seconds(SETTLE_SECS, TimerMode::Once)));
			continue;
		};
		if !clock.0.tick(time.delta()).is_finished()
			&& despawn.remaining_secs() > SPIRIT_DISSOLVE_SECS
		{
			continue;
		}
		if remaining == 0 {
			continue;
		}
		let effect = SpiritVeil::spawn(
			&mut commands,
			Passage::Departure,
			origin,
			hulls.get(parent.parent()).copied().unwrap_or(LocomotionCapsule::HUMANOID),
			tints.get(parent.parent()).copied().unwrap_or_default(),
			crate::spirit_intensity(),
		);
		commands
			.entity(visual)
			.try_insert((SpiritDissolveStarted, SpiritOverlap(effect)));
		remaining -= 1;
		debug!(?visual, ?effect, "retiring corpse dispersed as spirit wisps");
	}
}

#[cfg(test)]
mod tests {
	use super::*;
	use bevy::time::TimeUpdateStrategy;
	use std::time::Duration;

	#[test]
	fn dissolve_preserves_the_normal_parent_and_corpse_deadline() {
		let mut app = App::new();
		app.add_plugins((MinimalPlugins, TransformPlugin))
			.insert_resource(TimeUpdateStrategy::ManualDuration(Duration::from_millis(100)))
			.add_systems(PostUpdate, (crate::veil::advance, begin_spirit_dissolve).chain())
			.add_systems(Last, damage::tick_queued_despawns);
		let body = app.world_mut().spawn(DespawnAfter::seconds(2.0)).id();
		let visual = app
			.world_mut()
			.spawn((
				Corpse { source: None, point: Vec3::ZERO, inherited_velocity: Vec3::ZERO },
				CharacterRoot,
				PackedBody::default(),
				GlobalTransform::IDENTITY,
				ChildOf(body),
			))
			.id();
		app.update();
		app.update();
		assert!(app.world().get::<SpiritDissolveStarted>(visual).is_some());
		assert_eq!(app.world().get::<ChildOf>(visual).map(ChildOf::parent), Some(body));
		assert!(app
			.world()
			.get::<DespawnAfter>(body)
			.is_some_and(|clock| clock.remaining_secs() < 2.0));
		assert_ne!(app.world().get::<Visibility>(visual), Some(&Visibility::Hidden));
		for _ in 0..4 {
			app.update();
		}
		assert_ne!(app.world().get::<Visibility>(visual), Some(&Visibility::Hidden));
		let effect = app.world().get::<SpiritOverlap>(visual).unwrap().0;
		assert!(app
			.world()
			.get::<PackedBody>(visual)
			.is_some_and(|body| (0.1..0.5).contains(&body.dissolve)));
		for _ in 0..8 {
			app.update();
		}
		assert_eq!(app.world().get::<Visibility>(visual), Some(&Visibility::Hidden));
		for _ in 0..36 {
			app.update();
		}
		assert!(app.world().get_entity(effect).is_err());
		assert!(app.world().get_entity(body).is_err());
		assert!(app.world().get_entity(visual).is_err());
	}
}
